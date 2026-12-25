//! Validated download staging and comparison (ADRs 0056, 0064 and 0066).

pub(crate) mod retained;

use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context, Result};

use crate::api::Track;
use crate::audio_format::AudioFormat;
use crate::audio_tags::AudioTags;
use crate::config::DownloadConfig;
use crate::http_client::enclosure_client as download_client;
use crate::localization::message;
use crate::subscribe_service::DownloadWarning;
use musicindex_convert::ConversionOutcome;
use musicindex_feed::{SourceAction, SourceFailure, SourceInput};

const PUBLISHER_TAG_KEY: &str = "V4V_PUBLISHER";
const MAX_PATH_PART_CHARS: usize = 120;
/// The largest name of one file or folder in bytes, on Linux and macOS.
const MAX_FILE_NAME_BYTES: usize = 255;
/// The extension of a download with no known format. It is the longest one.
const UNKNOWN_FORMAT_EXTENSION: &str = "download";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedEnclosure {
    pub url: String,
    pub mime_type: Option<String>,
    /// The format that the URL or the media type declares, if any.
    pub format: Option<AudioFormat>,
}

impl SelectedEnclosure {
    fn from_action(action: SourceAction) -> Option<Self> {
        let SourceAction::Try { url, mime_type, .. } = action else {
            return None;
        };
        Some(Self {
            format: declared_format(mime_type.as_deref(), &url),
            url,
            mime_type,
        })
    }
}

#[derive(Debug)]
pub struct DownloadedTrack {
    /// Current on-disk location. Points at a staging directory until
    /// [`DownloadedTrack::finalize`] is called.
    pub path: PathBuf,
    /// Final destination under `music_dir`. Use this for DB writes that need
    /// the post-finalize path; the file may not exist there yet.
    pub final_path: PathBuf,
    pub enclosure: SelectedEnclosure,
    pub detected_format: AudioFormat,
    pub(crate) format_warning: Option<DownloadWarning>,
    pub conversion: ConversionOutcome,
    source_warning: Option<DownloadWarning>,
    input: Option<retained::RetainedArtifact>,
    staging_dir: Option<retained::OwnedStaging>,
}

impl DownloadedTrack {
    /// Move the staged file to its final destination under `music_dir` and
    /// remove the staging directory. Returns the final path on success.
    pub fn finalize(mut self) -> Result<PathBuf> {
        self.publish()
    }

    pub(crate) fn publish(&mut self) -> Result<PathBuf> {
        self.promote()?;
        self.cleanup()?;
        Ok(self.final_path.clone())
    }

    pub(crate) fn promote(&mut self) -> Result<()> {
        if self.path != self.final_path {
            if let Some(input) = &self.input {
                retained::validate_destination(input.music_dir(), &self.final_path)?;
            }
            if let Some(parent) = self.final_path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("create final directory {}", parent.display()))?;
            }
            if let Some(input) = &self.input {
                retained::validate_destination(input.music_dir(), &self.final_path)?;
            }
            anyhow::ensure!(
                !self.final_path.exists(),
                "App kept the existing destination file {}",
                self.final_path.display()
            );
            // Both paths are on music storage. Link publication refuses an existing entry atomically.
            fs::hard_link(&self.path, &self.final_path).with_context(|| {
                format!(
                    "promote staged download {} -> {}",
                    self.path.display(),
                    self.final_path.display()
                )
            })?;
            self.path = self.final_path.clone();
        }
        Ok(())
    }

    pub(crate) fn undo_promotion(&mut self, staged: &Path) -> Result<()> {
        fs::remove_file(&self.path).with_context(|| {
            format!(
                "restore uncommitted download to staging {}",
                staged.display()
            )
        })?;
        self.path = staged.to_path_buf();
        Ok(())
    }

    /// Drop the staged download without promoting it to `music_dir`.
    pub fn discard(mut self) {
        if let Err(error) = self.cleanup() {
            eprintln!(
                "[{}] {error:#}",
                chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
            );
        }
    }

    pub(crate) fn cleanup(&mut self) -> Result<()> {
        if let Some(dir) = &self.staging_dir {
            dir.cleanup()?;
            self.staging_dir = None;
        }
        Ok(())
    }

    pub(crate) fn validate_input(&self) -> Result<()> {
        self.input
            .as_ref()
            .ok_or_else(|| anyhow!("downloaded input was already released"))?
            .validate()
    }

    pub(crate) fn retry_conversion(&mut self, cfg: &DownloadConfig) -> Result<()> {
        self.validate_input()?;
        let input = self.input.as_ref().expect("validated retained input");
        if self.path != input.path() && self.path.exists() {
            fs::remove_file(&self.path).with_context(|| {
                format!("remove previous conversion output {}", self.path.display())
            })?;
        }
        self.path = input.path().to_path_buf();
        let partial = self.path.with_extension("flac");
        if partial != self.path && partial.exists() {
            fs::remove_file(&partial).with_context(|| {
                format!("remove failed conversion output {}", partial.display())
            })?;
        }
        self.detected_format = AudioFormat::detect_from_file(&self.path)?;
        self.final_path
            .set_extension(self.detected_format.canonical_extension());
        self.convert(cfg);
        Ok(())
    }

    fn convert(&mut self, cfg: &DownloadConfig) {
        if self.detected_format != AudioFormat::Wav {
            return;
        }
        let result = cfg
            .flac_path
            .as_ref()
            .map_err(|_| anyhow!("flac_path is invalid; correct the converter setting"))
            .and_then(|path| {
                musicindex_convert::convert_retaining_input(&self.path, path.as_deref())
                    .map_err(anyhow::Error::from)
            });
        match result {
            Ok((path, outcome)) => {
                self.path = path;
                self.final_path.set_extension("flac");
                self.detected_format = AudioFormat::Flac;
                self.conversion = outcome;
                self.format_warning.clone_from(&self.source_warning);
            }
            Err(error) => {
                self.conversion = ConversionOutcome::WavRetained;
                let error = format!("{error:#}");
                let mut warnings = self.source_warning.clone();
                DownloadWarning {
                    view_text: message(
                        "tag-download-wav-retained",
                        &[("error", error.as_str().into())],
                    ),
                    report_text: format!(
                        "App retained usable WAV input after conversion failed: {error}"
                    ),
                }
                .append_to(&mut warnings);
                self.format_warning = warnings;
            }
        }
    }
}

impl Drop for DownloadedTrack {
    fn drop(&mut self) {
        if let Err(error) = self.cleanup() {
            eprintln!(
                "[{}] {error:#}",
                chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
            );
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComparisonStatus {
    Match,
    Different,
    MissingSource,
    MissingTag,
    MissingBoth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonRow {
    pub field: &'static str,
    pub source_value: Option<String>,
    pub tag_value: Option<String>,
    pub status: ComparisonStatus,
}

/// Gives the first audio source of a track (ADR 0075 Decision E).
pub fn select_audio_enclosure(track: &Track) -> Option<SelectedEnclosure> {
    SelectedEnclosure::from_action(crate::media_sources::start_trial(track).1)
}

pub fn local_track_path(cfg: &DownloadConfig, track: &Track, extension: &str) -> PathBuf {
    let artist_dir = sanitize_path_part(
        track
            .track_artist
            .as_deref()
            .or(track.publisher_text.as_deref())
            .or(track.feed_guid.as_deref())
            .unwrap_or("unknown-artist"),
        MAX_FILE_NAME_BYTES,
    );
    let album_dir = sanitize_path_part(
        track
            .feed_title
            .as_deref()
            .or(track.feed_guid.as_deref())
            .unwrap_or("unknown-album"),
        MAX_FILE_NAME_BYTES,
    );
    let number = track
        .track_number
        .map_or_else(String::new, |number| format!("{number:02} - "));
    // A conversion can change the extension to FLAC, so the name keeps space
    // for the longer of the two.
    let extension_bytes = 1 + extension.len().max("flac".len());
    let title = sanitize_path_part(
        track
            .title
            .as_deref()
            .or(track.track_guid.as_deref())
            .unwrap_or("unknown-track"),
        MAX_FILE_NAME_BYTES - extension_bytes - number.len(),
    );
    let filename = format!("{number}{title}.{extension}");

    cfg.music_dir
        .join("artists")
        .join(artist_dir)
        .join(album_dir)
        .join(filename)
}

/// If `path` is a WAV file and the `flac` CLI is reachable (configured
/// executable, or `$PATH` when unset), re-encode it in place and return the new
/// FLAC path. Otherwise return `path` unchanged. Used by subscribe flows
/// that reuse a pre-existing local file so tag writes land on a taggable
/// container.
pub fn ensure_taggable_local_path(cfg: &DownloadConfig, path: &Path) -> PathBuf {
    if !matches!(AudioFormat::detect_from_file(path), Ok(AudioFormat::Wav)) {
        return path.to_path_buf();
    }
    let Ok(flac_path) = &cfg.flac_path else {
        eprintln!("App retained WAV file {} because flac_path is invalid. Correct the converter setting before converting this file.", path.display());
        return path.to_path_buf();
    };
    let flac_override = flac_path.as_deref();
    if !musicindex_convert::flac_cli_available(flac_override) {
        eprintln!(
            "ensure_taggable_local_path: flac CLI not reachable (override: {:?}); leaving {} as WAV",
            flac_override,
            path.display()
        );
        return path.to_path_buf();
    }
    match musicindex_convert::transcode_wav_to_flac(path, flac_override) {
        Ok(flac_path) => flac_path,
        Err(err) => {
            eprintln!(
                "ensure_taggable_local_path: WAV→FLAC transcode failed for {}: {:#}",
                path.display(),
                err
            );
            path.to_path_buf()
        }
    }
}

/// Stop and byte progress of one queue job (ADR 0124 Decision 6).
#[derive(Clone, Debug, Default)]
pub(crate) struct DownloadControl {
    state: Arc<AtomicU8>,
    more_tracks: Arc<AtomicBool>,
    current_track: Arc<Mutex<Option<DownloadTrackIdentity>>>,
    progress: Arc<Mutex<Option<(DownloadBytes, Instant)>>>,
}

#[derive(Clone, Debug)]
struct DownloadTrackIdentity {
    id: i64,
    guid: Option<String>,
}

/// The received bytes and the response length (ADR 0124 Decision 6).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DownloadBytes {
    pub(crate) received: u64,
    pub(crate) length: Option<u64>,
}

impl DownloadBytes {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the ring uses display precision"
    )]
    pub(crate) fn fraction(self) -> f32 {
        self.length
            .filter(|length| *length > 0)
            .map_or(0.0, |length| {
                (self.received as f32 / length as f32).clamp(0.0, 1.0)
            })
    }
}

impl DownloadControl {
    // ADR 0124 Decision 6: one worker owns each track's ending claim.
    const RUNNING: u8 = 0;
    const ENDING: u8 = 1;
    const LAST_ENDING: u8 = 2;
    const STOP_AFTER_ENDING: u8 = 3;
    const STOPPED: u8 = 4;

    pub(crate) fn stop(&self) -> bool {
        self.state
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |state| match state {
                Self::RUNNING => Some(Self::STOPPED),
                Self::ENDING => Some(Self::STOP_AFTER_ENDING),
                _ => None,
            })
            .is_ok()
    }

    pub(crate) fn same_job(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }

    pub(crate) fn is_stopped(&self) -> bool {
        matches!(
            self.state.load(Ordering::Acquire),
            Self::STOPPED | Self::STOP_AFTER_ENDING
        )
    }

    pub(crate) fn set_more_tracks(&self, more: bool) {
        self.more_tracks.store(more, Ordering::Release);
    }

    /// Claims publication or failure recording for this track (ADR 0124 Decision 6).
    pub(crate) fn claim_ending(&self) -> Result<()> {
        let ending = if self.more_tracks.load(Ordering::Acquire) {
            Self::ENDING
        } else {
            Self::LAST_ENDING
        };
        match self.state.compare_exchange(
            Self::RUNNING,
            ending,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(Self::ENDING | Self::LAST_ENDING | Self::STOP_AFTER_ENDING) => Ok(()),
            Err(_) => Err(musicindex_fetch::DownloadError::Stopped.into()),
        }
    }

    /// Releases a completed track before the next release track (ADR 0124 Decision 6).
    pub(crate) fn finish_track(&self) -> Result<()> {
        let _ = self
            .state
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |state| match state {
                Self::ENDING => Some(Self::RUNNING),
                Self::STOP_AFTER_ENDING => Some(Self::STOPPED),
                _ => None,
            });
        self.check()
    }

    pub(crate) fn set_current_track(&self, id: i64, guid: Option<String>) {
        if let Ok(mut track) = self.current_track.lock() {
            if let Ok(mut progress) = self.progress.lock() {
                *progress = None;
            }
            *track = Some(DownloadTrackIdentity { id, guid });
        }
    }

    pub(crate) fn current_track_bytes(&self) -> Option<(i64, Option<String>, DownloadBytes)> {
        let track = self.current_track.lock().ok()?;
        let track = track.as_ref()?;
        Some((track.id, track.guid.clone(), self.bytes()?))
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.is_stopped() {
            return Err(musicindex_fetch::DownloadError::Stopped.into());
        }
        Ok(())
    }

    pub(crate) fn bytes(&self) -> Option<DownloadBytes> {
        self.progress.lock().ok()?.as_ref().map(|(bytes, _)| *bytes)
    }

    pub(crate) fn report(&self, bytes: DownloadBytes, now: Instant, finished: bool) {
        if let Ok(mut progress) = self.progress.lock() {
            let send = finished
                || progress.as_ref().is_none_or(|(last, at)| {
                    bytes.length != last.length
                        || bytes.length.is_some_and(|length| {
                            length > 0
                                && u128::from(bytes.received.abs_diff(last.received)) * 100
                                    >= u128::from(length)
                        })
                        || now.duration_since(*at) >= Duration::from_millis(250)
                        || bytes.received < last.received
                });
            if send {
                *progress = Some((bytes, now));
            }
        }
    }
}

/// Finds a stopped download through service error context (ADR 0124 Decision 6).
pub(crate) fn download_stopped(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<musicindex_fetch::DownloadError>(),
            Some(musicindex_fetch::DownloadError::Stopped)
        )
    })
}

pub fn download_track(cfg: &DownloadConfig, track: &Track) -> Result<DownloadedTrack> {
    download_track_observed(cfg, track, &DownloadControl::default())
}

pub(crate) fn download_track_observed(
    cfg: &DownloadConfig,
    track: &Track,
    control: &DownloadControl,
) -> Result<DownloadedTrack> {
    download_track_with(cfg, track, control, |url, path, observe| {
        musicindex_fetch::download_enclosure_observed(&download_client()?, url, path, observe)
    })
}

fn download_track_with(
    cfg: &DownloadConfig,
    track: &Track,
    control: &DownloadControl,
    mut download: impl FnMut(
        &str,
        &Path,
        &mut dyn FnMut(musicindex_fetch::Progress) -> ControlFlow<()>,
    ) -> std::result::Result<
        musicindex_fetch::Download,
        musicindex_fetch::DownloadError,
    >,
) -> Result<DownloadedTrack> {
    control.check()?;
    let (mut trial, first) = crate::media_sources::start_trial(track);
    let mut enclosure = SelectedEnclosure::from_action(first)
        .ok_or_else(|| anyhow!("no supported audio enclosure"))?;
    let staging = create_staging_dir(cfg)?;
    let staging_dir = staging.path();

    // Helper that cleans the staging dir if we bail out before constructing
    // DownloadedTrack (which would otherwise own the cleanup).
    let cleanup_on_err = |err: anyhow::Error| -> anyhow::Error {
        if let Err(cleanup) = staging.cleanup() {
            return err.context(format!("{cleanup:#}"));
        }
        err
    };

    // musicindex ADR 0150 R-SOURCEORDER-2 item 5: after a failed source, the
    // download tries the next one. The error is the error of the last source.
    let (staged, detected_format) = loop {
        let staged = staging_dir.join(staged_file_name(cfg, track, &enclosure));
        let (failure, error) =
            match download_source(&enclosure.url, &staged, control, &mut download) {
                Ok(format) => break (staged, format),
                Err(SourceError::Final(error)) => return Err(cleanup_on_err(error)),
                Err(SourceError::Failed(failure, error)) => (failure, error),
            };
        match SelectedEnclosure::from_action(trial.step(SourceInput::Failed(failure))) {
            Some(next) => enclosure = next,
            None => return Err(cleanup_on_err(error)),
        }
    };
    let declared_format = enclosure.format;

    let format_warning = declared_format
        .filter(|declared| *declared != detected_format)
        .map(|declared| {
            let declared = declared.display_label();
            let detected = detected_format.display_label();
            DownloadWarning {
                view_text: message(
                    "tag-download-format-mismatch",
                    &[("declared", declared.into()), ("detected", detected.into())],
                ),
                report_text: format!("RSS declared {declared} but file is {detected}"),
            }
        });

    // Rename within the staging dir so the extension matches the detected
    // container before we hand the file to the tagging pipeline.
    let current_path = if declared_format != Some(detected_format) {
        let stem = staged
            .file_stem()
            .map(|s| s.to_os_string())
            .unwrap_or_default();
        let mut renamed_name = stem;
        renamed_name.push(".");
        renamed_name.push(detected_format.canonical_extension());
        let renamed = staging_dir.join(&renamed_name);
        if renamed != staged {
            if let Err(err) = fs::rename(&staged, &renamed)
                .with_context(|| format!("rename {} -> {}", staged.display(), renamed.display()))
            {
                return Err(cleanup_on_err(err));
            }
        }
        renamed
    } else {
        staged
    };

    // Recompute the final path from the (possibly upgraded) format so the
    // caller can move the staged file into music_dir at finalize time.
    let final_path = local_track_path(cfg, track, detected_format.canonical_extension());

    let input = retained::RetainedArtifact::capture(&cfg.music_dir, &current_path)
        .map_err(cleanup_on_err)?;
    let mut downloaded = DownloadedTrack {
        path: current_path,
        final_path,
        enclosure,
        detected_format,
        source_warning: format_warning.clone(),
        format_warning,
        conversion: ConversionOutcome::NotRequired,
        input: Some(input),
        staging_dir: Some(staging),
    };
    downloaded.convert(cfg);
    Ok(downloaded)
}

/// The end of one source in a download.
enum SourceError {
    /// The source failed, and the trial selects the next one.
    Failed(SourceFailure, anyhow::Error),
    /// A stop, a file limit or a local file error. No other source can help.
    Final(anyhow::Error),
}

fn staged_file_name(
    cfg: &DownloadConfig,
    track: &Track,
    enclosure: &SelectedEnclosure,
) -> std::ffi::OsString {
    let extension = enclosure.format.map_or(UNKNOWN_FORMAT_EXTENSION, |format| {
        format.canonical_extension()
    });
    // The bytes can have a different format from the declared one. The name has
    // space for each extension that the file can get.
    local_track_path(cfg, track, UNKNOWN_FORMAT_EXTENSION)
        .with_extension(extension)
        .file_name()
        .map_or_else(|| format!("track.{extension}").into(), ToOwned::to_owned)
}

/// Downloads one source to `staged` and gives the format of its bytes.
fn download_source(
    url: &str,
    staged: &Path,
    control: &DownloadControl,
    download: &mut impl FnMut(
        &str,
        &Path,
        &mut dyn FnMut(musicindex_fetch::Progress) -> ControlFlow<()>,
    ) -> std::result::Result<
        musicindex_fetch::Download,
        musicindex_fetch::DownloadError,
    >,
) -> std::result::Result<AudioFormat, SourceError> {
    // musicindex ADR 0092 R-STATION-1 item 5: the download comes from the
    // shared crate. It leaves no file at `staged` when it fails.
    let mut latest = DownloadBytes::default();
    let result = download(url, staged, &mut |progress| {
        latest = DownloadBytes {
            received: progress.received,
            length: progress.length,
        };
        control.report(latest, Instant::now(), false);
        if control.is_stopped() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    control.report(latest, Instant::now(), true);
    if let Err(error) = result {
        if control.is_stopped() {
            return Err(SourceError::Final(
                musicindex_fetch::DownloadError::Stopped.into(),
            ));
        }
        let failure = crate::remote_media::source_failure(&error);
        // ADR 0116 task 001: keep the host and status without the full URL.
        let error = match error {
            musicindex_fetch::DownloadError::Status { url, status } => {
                crate::remote_media::MediaHttpError::from_url(&url, status).into()
            }
            error => anyhow::Error::new(error).context(format!("download enclosure {url}")),
        };
        return Err(match failure {
            Some(failure) => SourceError::Failed(failure, error),
            None => SourceError::Final(error),
        });
    }

    // The bytes must be a container we support. Falling back to the declared
    // format here would relabel a redirect landing page as the expected audio
    // format, and the mismatch warning would never fire (ADR 0056).
    AudioFormat::detect_from_file(staged).map_err(|error| {
        SourceError::Failed(
            SourceFailure::Undecodable,
            error.context(format!(
                "downloaded enclosure for {url} is not a supported audio container"
            )),
        )
    })
}

fn create_staging_dir(cfg: &DownloadConfig) -> Result<retained::OwnedStaging> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    fs::create_dir_all(&cfg.music_dir)
        .with_context(|| format!("prepare download storage {}", cfg.music_dir.display()))?;
    let staging_root = cfg.music_dir.join(".hitit-staging");
    retained::validate_destination(&cfg.music_dir, &staging_root.join("new"))?;
    let dir = staging_root.join(format!("{pid}-{nanos}-{seq}"));
    fs::create_dir_all(&dir)
        .with_context(|| format!("create staging directory {}", dir.display()))?;
    retained::OwnedStaging::capture(&cfg.music_dir, dir)
}

pub fn compare_track_tags(track: &Track, tags: &AudioTags) -> Vec<ComparisonRow> {
    let mut rows = vec![
        comparison_row(
            "Title",
            track
                .title
                .as_deref()
                .map(crate::audio_tags::sanitize_title_text),
            tags.title.as_deref(),
        ),
        comparison_row(
            "Artist",
            track.track_artist.as_deref(),
            tags.artist.as_deref(),
        ),
        comparison_row(
            "Album/Feed",
            track.feed_title.as_deref(),
            tags.album.as_deref(),
        ),
        comparison_row(
            "Track #",
            track.track_number.map(|number| number.to_string()),
            tags.track_number.clone(),
        ),
        comparison_row(
            "Publisher",
            track.publisher_text.as_deref(),
            tags.custom.get(PUBLISHER_TAG_KEY).map(String::as_str),
        ),
    ];
    if normalized(track.release_artist.as_deref()).is_some() {
        rows.push(comparison_row(
            "Album artist",
            track.release_artist.as_deref(),
            tags.fields
                .iter()
                .find(|field| field.frame_id == "TPE2")
                .map(|field| field.value.as_str()),
        ));
    }
    rows
}

/// Gives the declared format of a source. The URL extension wins over the
/// media type, because feeds frequently declare an incorrect type.
fn declared_format(mime_type: Option<&str>, url: &str) -> Option<AudioFormat> {
    AudioFormat::from_url_extension(url)
        .or_else(|| mime_type.and_then(AudioFormat::from_declared_mime))
}

fn comparison_row(
    field: &'static str,
    source_value: Option<impl AsRef<str>>,
    tag_value: Option<impl AsRef<str>>,
) -> ComparisonRow {
    let source_value = source_value.and_then(|value| normalized(Some(value.as_ref())));
    let tag_value = tag_value.and_then(|value| normalized(Some(value.as_ref())));
    let status = match (&source_value, &tag_value) {
        (Some(source), Some(tag)) if source == tag => ComparisonStatus::Match,
        (Some(_), Some(_)) => ComparisonStatus::Different,
        (Some(_), None) => ComparisonStatus::MissingTag,
        (None, Some(_)) => ComparisonStatus::MissingSource,
        (None, None) => ComparisonStatus::MissingBoth,
    };

    ComparisonRow {
        field,
        source_value,
        tag_value,
        status,
    }
}

fn normalized(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn sanitize_path_part(value: &str, max_bytes: usize) -> String {
    let mut out = String::new();
    for ch in value.trim().chars() {
        match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' if !out.ends_with('-') => {
                out.push('-');
            }
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => {}
            ch if ch.is_control() => {
                if !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
            }
            ch => out.push(ch),
        }
    }

    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let out = out.trim_matches([' ', '.']);
    let out = truncate_path_part(out, MAX_PATH_PART_CHARS, max_bytes);
    if out.is_empty() {
        "unknown".into()
    } else if is_reserved_path_part(&out) {
        format!("_{out}")
    } else {
        out
    }
}

fn truncate_path_part(value: &str, max_chars: usize, max_bytes: usize) -> String {
    let end = value
        .char_indices()
        .take(max_chars)
        .map(|(start, ch)| start + ch.len_utf8())
        .take_while(|end| *end <= max_bytes)
        .last()
        .unwrap_or(0);
    value[..end].trim_matches([' ', '.']).to_string()
}

fn is_reserved_path_part(value: &str) -> bool {
    let upper = value.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "." | ".."
            | "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

#[cfg(test)]
mod tests {

    #[test]
    fn adr_0162_download_warnings_keep_complete_messages() {
        let mismatch = super::message(
            "tag-download-format-mismatch",
            &[("declared", "MP3".into()), ("detected", "WAV".into())],
        );
        assert_eq!(mismatch, "RSS declared MP3 but file is WAV");
        let conversion = super::message(
            "tag-download-wav-retained",
            &[("error", "converter unavailable".into())],
        );
        assert_eq!(
            conversion,
            "App retained usable WAV input after conversion failed: converter unavailable"
        );
        assert_eq!(
            super::message(
                "tag-download-warnings",
                &[("source", mismatch.into()), ("conversion", conversion.into())],
            ),
            "RSS declared MP3 but file is WAV; App retained usable WAV input after conversion failed: converter unavailable"
        );
    }

    #[test]
    fn adr_0066_invalid_converter_preserves_downloads_and_retains_wav() {
        use std::io::{Read, Write};
        for (extension, body) in [
            ("mp3", b"ID3\x04\x00\x00\x00\x00\x00\x00mp3data".as_slice()),
            ("wav", b"RIFF\x24\x00\x00\x00WAVEfmt ".as_slice()),
        ] {
            let listener = crate::test_ports::fresh_local_listener().unwrap();
            let url = format!(
                "http://{}/audio.{extension}",
                listener.local_addr().unwrap()
            );
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .unwrap();
                #[expect(
                    clippy::unused_io_amount,
                    reason = "the mock server drains one read into an oversized buffer, so read_exact would block"
                )]
                stream.read(&mut [0; 2048]).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            });
            let temp = tempfile::tempdir().unwrap();
            let text = format!("music_dir = {:?}\nflac_path = false\n", temp.path());
            let cfg = crate::config::ConfigSnapshot::from_bytes(
                std::path::Path::new("fixture.toml"),
                text.into_bytes(),
            )
            .unwrap()
            .downloads()
            .unwrap();
            let mut item = track();
            item.enclosure_url = Some(url);
            item.enclosure_bytes = Some(i64::try_from(body.len()).unwrap());
            let downloaded = download_track(&cfg, &item).unwrap();
            assert_eq!(fs::read(&downloaded.path).unwrap(), body);
            if extension == "wav" {
                assert!(downloaded
                    .format_warning
                    .as_ref()
                    .unwrap()
                    .view_text
                    .contains("flac_path is invalid"));
            }
            let final_path = downloaded.finalize().unwrap();
            assert_eq!(
                super::ensure_taggable_local_path(&cfg, &final_path),
                final_path
            );
            assert_eq!(fs::read(&final_path).unwrap(), body);
            server.join().unwrap();
        }
    }

    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;

    use super::{
        compare_track_tags, download_track, local_track_path, select_audio_enclosure,
        staged_file_name, ComparisonRow, ComparisonStatus, SelectedEnclosure, MAX_PATH_PART_CHARS,
        PUBLISHER_TAG_KEY,
    };
    use crate::api::{SourceEnclosure, Track};
    use crate::audio_format::AudioFormat;
    use crate::audio_tags::AudioTags;
    use crate::config::DownloadConfig;

    fn track() -> Track {
        Track {
            track_guid: Some("track-guid".into()),
            feed_guid: Some("feed-guid".into()),
            feed_title: Some("Feed / Title".into()),
            title: Some("Song: Title?".into()),
            track_number: Some(4),
            track_artist: Some("Artist".into()),
            publisher_text: Some("Wavlake".into()),
            ..Track::default()
        }
    }

    #[test]
    fn musicindex_adr_0150_enclosure_comes_before_the_alternates() {
        let mut track = track();
        track.source_enclosures = Some(vec![
            SourceEnclosure {
                url: Some("https://example.com/notes.txt".into()),
                mime_type: Some("text/plain".into()),
                is_primary: Some(false),
                ..SourceEnclosure::default()
            },
            SourceEnclosure {
                url: Some("https://example.com/song.mp3".into()),
                mime_type: Some("audio/mpeg".into()),
                bytes: Some(123),
                is_primary: Some(true),
                ..SourceEnclosure::default()
            },
            SourceEnclosure {
                url: Some("https://example.com/alt.flac".into()),
                mime_type: Some("audio/flac".into()),
                is_primary: Some(false),
                ..SourceEnclosure::default()
            },
        ]);

        assert_eq!(
            select_audio_enclosure(&track),
            Some(SelectedEnclosure {
                url: "https://example.com/song.mp3".into(),
                mime_type: Some("audio/mpeg".into()),
                format: Some(AudioFormat::Mp3),
            })
        );
    }

    #[test]
    fn falls_back_to_track_enclosure_url() {
        let mut track = track();
        track.enclosure_url = Some("https://example.com/song.mp3?download=1".into());

        assert_eq!(
            select_audio_enclosure(&track).map(|enclosure| enclosure.url),
            Some("https://example.com/song.mp3?download=1".into())
        );
    }

    #[test]
    fn url_extension_overrides_lying_mime() {
        let mut track = track();
        track.source_enclosures = Some(vec![SourceEnclosure {
            url: Some("https://example.com/song.wav".into()),
            mime_type: Some("audio/mpeg".into()),
            is_primary: Some(true),
            ..SourceEnclosure::default()
        }]);

        let selected = select_audio_enclosure(&track).expect("selected");
        assert_eq!(selected.format, Some(AudioFormat::Wav));
    }

    #[test]
    fn builds_deterministic_sanitized_local_path() {
        let cfg = DownloadConfig {
            music_dir: "/tmp/hitit-test".into(),
            flac_path: Ok(None),
        };

        assert_eq!(
            local_track_path(&cfg, &track(), "mp3"),
            PathBuf::from("/tmp/hitit-test")
                .join("artists")
                .join("Artist")
                .join("Feed - Title")
                .join("04 - Song- Title-.mp3")
        );
    }

    #[test]
    fn sanitizes_ntfs_reserved_names_and_trailing_dots() {
        let cfg = DownloadConfig {
            music_dir: "/tmp/hitit-test".into(),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.track_artist = Some("CON".into());
        track.feed_title = Some("AUX.".into());
        track.title = Some("NUL ".into());

        assert_eq!(
            local_track_path(&cfg, &track, "mp3"),
            PathBuf::from("/tmp/hitit-test")
                .join("artists")
                .join("_CON")
                .join("_AUX")
                .join("04 - _NUL.mp3")
        );
    }

    #[test]
    fn sanitizes_control_chars_and_caps_segment_length() {
        let cfg = DownloadConfig {
            music_dir: "/tmp/hitit-test".into(),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.track_artist = Some("Artist\tName".into());
        track.feed_title = Some("Feed\0Title".into());
        track.title = Some("a".repeat(150));

        let path = local_track_path(&cfg, &track, "mp3");

        assert_eq!(
            path.parent().expect("parent"),
            PathBuf::from("/tmp/hitit-test")
                .join("artists")
                .join("Artist Name")
                .join("Feed Title")
        );
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("utf8 filename");
        assert_eq!(
            filename.len(),
            "04 - ".len() + MAX_PATH_PART_CHARS + ".mp3".len()
        );
    }

    /// One file name holds 255 bytes on Linux. A Japanese character uses three
    /// bytes, so a limit in characters only gives a name that no file can have.
    #[test]
    fn a_long_title_of_another_script_gives_names_that_a_file_can_have() {
        let folder = tempfile::tempdir().expect("folder");
        let cfg = DownloadConfig {
            music_dir: folder.path().to_path_buf(),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.track_artist = Some("音".repeat(150));
        track.feed_title = Some("é".repeat(150));
        track.title = Some("🎵".repeat(150));
        track.track_number = Some(1234);
        track.enclosure_url = Some("https://audio.test/song.mp3".into());
        track.enclosure_type = Some("audio/mpeg".into());

        for extension in ["mp3", "wav", "flac"] {
            let path = local_track_path(&cfg, &track, extension);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("create folders");
            std::fs::write(&path, b"audio").expect("write the file");
            std::fs::write(path.with_extension("flac"), b"audio").expect("write the FLAC file");
        }
        for format in [None, Some(AudioFormat::Mp3), Some(AudioFormat::Wav)] {
            let mut enclosure = select_audio_enclosure(&track).expect("enclosure");
            enclosure.format = format;
            let staged = folder
                .path()
                .join(staged_file_name(&cfg, &track, &enclosure));
            std::fs::write(&staged, b"audio").expect("write the staged file");
            std::fs::write(staged.with_extension("flac"), b"audio").expect("write the FLAC file");
        }
    }

    #[test]
    fn compares_source_fields_to_tag_fields() {
        let mut custom = BTreeMap::new();
        custom.insert(PUBLISHER_TAG_KEY.into(), "Wavlake".into());
        let tags = AudioTags {
            title: Some("Song: Title?".into()),
            artist: Some("Other Artist".into()),
            album: None,
            track_number: Some("4".into()),
            custom,
            ..AudioTags::default()
        };

        assert_eq!(
            compare_track_tags(&track(), &tags),
            vec![
                ComparisonRow {
                    field: "Title",
                    source_value: Some("Song: Title?".into()),
                    tag_value: Some("Song: Title?".into()),
                    status: ComparisonStatus::Match,
                },
                ComparisonRow {
                    field: "Artist",
                    source_value: Some("Artist".into()),
                    tag_value: Some("Other Artist".into()),
                    status: ComparisonStatus::Different,
                },
                ComparisonRow {
                    field: "Album/Feed",
                    source_value: Some("Feed / Title".into()),
                    tag_value: None,
                    status: ComparisonStatus::MissingTag,
                },
                ComparisonRow {
                    field: "Track #",
                    source_value: Some("4".into()),
                    tag_value: Some("4".into()),
                    status: ComparisonStatus::Match,
                },
                ComparisonRow {
                    field: "Publisher",
                    source_value: Some("Wavlake".into()),
                    tag_value: Some("Wavlake".into()),
                    status: ComparisonStatus::Match,
                },
            ]
        );
    }

    #[test]
    fn downloads_selected_mp3_to_local_path() {
        let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
        let addr = listener.local_addr().expect("listener addr");
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            std::io::Write::write_all(
                &mut stream,
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 17\r\nConnection: close\r\n\r\nID3\x04\x00\x00\x00\x00\x00\x00mp3data",
            )
            .expect("write response");
        });

        let temp = tempfile::tempdir().expect("tempdir");
        let cfg = DownloadConfig {
            music_dir: temp.path().join("music"),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.enclosure_url = Some(format!("http://{addr}/song.mp3"));
        let downloaded = download_track(&cfg, &track).expect("download");

        let expected_final = temp
            .path()
            .join("music")
            .join("artists")
            .join("Artist")
            .join("Feed - Title")
            .join("04 - Song- Title-.mp3");
        assert_eq!(downloaded.final_path, expected_final);
        assert_ne!(
            downloaded.path, expected_final,
            "staged path should differ from final until finalize()"
        );
        assert_eq!(
            fs::read(&downloaded.path).expect("read staged"),
            b"ID3\x04\x00\x00\x00\x00\x00\x00mp3data"
        );
        let final_path = downloaded.finalize().expect("finalize");
        assert_eq!(final_path, expected_final);
        assert_eq!(
            fs::read(&final_path).expect("read final"),
            b"ID3\x04\x00\x00\x00\x00\x00\x00mp3data"
        );
    }

    /// ADR 0056: a `Location` value with a raw space is followed. The crate
    /// download (musicindex ADR 0092 R-STATION-1 item 5) uses the
    /// `tower-http` of the HitIt lock file. Version 0.6.8 did not follow
    /// this redirect and gave HTTP 301 (2026-11-23). Version 0.6.11 follows
    /// it.
    #[test]
    fn follows_enclosure_redirect_instead_of_saving_redirect_body() {
        let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
        let addr = listener.local_addr().expect("listener addr");
        std::thread::spawn(move || {
            let (mut redirect_stream, _) = listener.accept().expect("accept redirect request");
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut redirect_stream, &mut buf);
            let location = format!("http://{addr}/Music/song file.mp3");
            let response = format!(
                "HTTP/1.1 301 Moved Permanently\r\nLocation: {location}\r\nContent-Type: text/html\r\nContent-Length: 8\r\nConnection: close\r\n\r\nredirect"
            );
            std::io::Write::write_all(&mut redirect_stream, response.as_bytes())
                .expect("write redirect response");

            let (mut audio_stream, _) = listener.accept().expect("accept audio request");
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut audio_stream, &mut buf);
            std::io::Write::write_all(
                &mut audio_stream,
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 17\r\nConnection: close\r\n\r\nID3\x04\x00\x00\x00\x00\x00\x00mp3data",
            )
            .expect("write audio response");
        });

        let temp = tempfile::tempdir().expect("tempdir");
        let cfg = DownloadConfig {
            music_dir: temp.path().join("music"),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.enclosure_url = Some(format!("http://{addr}/song.mp3"));
        track.enclosure_bytes = Some(17);
        let downloaded = download_track(&cfg, &track).expect("download");

        assert_eq!(
            fs::read(&downloaded.path).expect("read staged"),
            b"ID3\x04\x00\x00\x00\x00\x00\x00mp3data"
        );
    }

    /// R56-5-02: container detection, not a byte-count comparison, rejects a
    /// non-audio body. The declared count equals the served length, so only
    /// container detection can cause the rejection (ADR 0056, amended
    /// 2026-10-03).
    #[test]
    fn adr_0056_no_length_check_container_detection_rejects_non_audio_body() {
        let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
        let addr = listener.local_addr().expect("listener addr");
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            std::io::Write::write_all(
                &mut stream,
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 18\r\nConnection: close\r\n\r\n<html>moved</html>",
            )
            .expect("write response");
        });

        let temp = tempfile::tempdir().expect("tempdir");
        let cfg = DownloadConfig {
            music_dir: temp.path().join("music"),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.enclosure_url = Some(format!("http://{addr}/song.mp3"));
        track.enclosure_bytes = Some(18);

        let error = download_track(&cfg, &track)
            .expect_err("a non-audio body must not be promoted as a track");

        assert!(
            error
                .to_string()
                .contains("not a supported audio container"),
            "error should explain the container rejection: {error}"
        );
        assert!(
            fs::read_dir(cfg.music_dir.join(".hitit-staging"))
                .expect("read staging root")
                .next()
                .is_none(),
            "staging must be cleaned after a rejected download"
        );
    }

    /// musicindex ADR 0150 R-SOURCEORDER-2 items 2 and 5: an HTTP error, a cut
    /// body and a page that is not audio each give the next source.
    #[test]
    fn musicindex_adr_0150_download_tries_the_next_source_after_each_failure() {
        use std::io::{Read, Write};
        const MP3: &[u8] = b"ID3\x04\x00\x00\x00\x00\x00\x00mp3data";
        let answers: [(&str, usize, &[u8]); 4] = [
            ("404 Not Found", 0, b""),
            ("200 OK", 900, MP3),
            ("200 OK", 18, b"<html>moved</html>"),
            ("200 OK", MP3.len(), MP3),
        ];
        let listener = crate::test_ports::fresh_local_listener().unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            answers.map(|(status, length, body)| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0_u8; 2048];
                let count = stream.read(&mut request).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                stream.write_all(body).unwrap();
                let request = String::from_utf8_lossy(&request[..count]).into_owned();
                request.split(' ').nth(1).unwrap().to_owned()
            })
        });
        let temp = tempfile::tempdir().unwrap();
        let cfg = DownloadConfig {
            music_dir: temp.path().join("music"),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.source_enclosures = Some(
            ["a.flac", "b.mp3", "c.mp3", "d.mp3"]
                .iter()
                .enumerate()
                .map(|(position, name)| SourceEnclosure {
                    url: Some(format!("{base}/{name}")),
                    is_primary: Some(position == 0),
                    position: i64::try_from(position).ok(),
                    ..SourceEnclosure::default()
                })
                .collect(),
        );

        let downloaded = download_track(&cfg, &track).expect("the last source is good");

        assert_eq!(
            server.join().unwrap(),
            ["/a.flac", "/b.mp3", "/c.mp3", "/d.mp3"]
        );
        assert_eq!(downloaded.enclosure.url, format!("{base}/d.mp3"));
        assert!(downloaded.format_warning.is_none());
        assert_eq!(fs::read(&downloaded.path).unwrap(), MP3);
        assert!(downloaded.final_path.ends_with("04 - Song- Title-.mp3"));
    }

    /// R56-5-01: a declared enclosure byte count that disagrees with the
    /// served body, larger and smaller, does not block the download (ADR
    /// 0056, amended 2026-10-03).
    #[test]
    fn adr_0056_no_length_check_downloads_and_promotes_mismatched_lengths() {
        for (declared_bytes, body) in [
            (
                8_i64,
                b"ID3\x04\x00\x00\x00\x00\x00\x00much-longer-than-declared".as_slice(),
            ),
            (
                10_000_i64,
                b"ID3\x04\x00\x00\x00\x00\x00\x00short".as_slice(),
            ),
        ] {
            let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
            let addr = listener.local_addr().expect("listener addr");
            let response_body = body.to_vec();
            std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().expect("accept request");
                let mut buf = [0_u8; 1024];
                let _ = std::io::Read::read(&mut stream, &mut buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    response_body.len()
                );
                std::io::Write::write_all(&mut stream, header.as_bytes()).expect("write header");
                std::io::Write::write_all(&mut stream, &response_body).expect("write body");
            });

            let temp = tempfile::tempdir().expect("tempdir");
            let cfg = DownloadConfig {
                music_dir: temp.path().join("music"),
                flac_path: Ok(None),
            };
            let mut track = track();
            track.enclosure_url = Some(format!("http://{addr}/song.mp3"));
            track.enclosure_bytes = Some(declared_bytes);

            let downloaded = download_track(&cfg, &track)
                .expect("a declared byte count must not block a valid download");
            let final_path = downloaded.finalize().expect("finalize");
            assert_eq!(fs::read(&final_path).expect("read final"), body);
        }
    }

    /// R56-5-03: the transport, not an enclosure byte-count comparison this
    /// app owns, fails a body that ends before its declared `Content-Length`
    /// (ADR 0056, amended 2026-10-03).
    #[test]
    fn adr_0056_no_length_check_truncated_transfer_fails_the_download() {
        let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
        let addr = listener.local_addr().expect("listener addr");
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            std::io::Write::write_all(
                &mut stream,
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 20\r\nConnection: close\r\n\r\nID3\x04\x00\x00\x00\x00\x00\x00short",
            )
            .expect("write truncated response");
            // The stream closes here, before the declared 20 bytes arrive.
        });

        let temp = tempfile::tempdir().expect("tempdir");
        let cfg = DownloadConfig {
            music_dir: temp.path().join("music"),
            flac_path: Ok(None),
        };
        let mut track = track();
        track.enclosure_url = Some(format!("http://{addr}/song.mp3"));
        track.enclosure_bytes = None;

        download_track(&cfg, &track)
            .expect_err("a body shorter than its declared Content-Length must fail");

        assert!(
            fs::read_dir(cfg.music_dir.join(".hitit-staging"))
                .expect("read staging root")
                .next()
                .is_none(),
            "staging must be cleaned after a rejected download"
        );
    }

    /// R56-5-04: the removed length check leaves no trace in `src/` (ADR
    /// 0056, amended 2026-10-03). The banned text is split into parts so this
    /// check does not flag its own source line.
    #[test]
    fn adr_0056_no_length_check_leaves_no_trace_in_src() {
        let banned_fn = ["validate_downloaded", "_size"].concat();
        let banned_phrase = ["size", " ", "mismatch"].concat();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut violations = Vec::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).expect("read a src directory") {
                let entry = entry.expect("read a src directory entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                    continue;
                }
                let source = fs::read_to_string(&path).expect("read a source file");
                for (line_number, line) in source.lines().enumerate() {
                    if line.contains(banned_fn.as_str()) || line.contains(banned_phrase.as_str()) {
                        violations.push(format!("{}:{}: {line}", path.display(), line_number + 1));
                    }
                }
            }
        }
        assert!(
            violations.is_empty(),
            "ADR 0056 removed enclosure length check left a trace:\n{}",
            violations.join("\n")
        );
    }
}

#[cfg(test)]
mod adr_0124_tests {
    use super::*;

    #[test]
    fn adr_0124_ending_claim_refuses_a_final_stop() {
        let control = DownloadControl::default();
        control.claim_ending().unwrap();
        assert!(!control.stop());
        assert!(!control.is_stopped());
        control.check().unwrap();
    }

    #[test]
    fn adr_0124_stopped_control_refuses_an_ending_claim() {
        let control = DownloadControl::default();
        assert!(control.stop());
        assert!(download_stopped(&control.claim_ending().unwrap_err()));
        assert!(download_stopped(&control.check().unwrap_err()));
    }

    #[test]
    fn adr_0124_release_stop_during_ending_prevents_the_next_track() {
        let control = DownloadControl::default();
        control.set_more_tracks(true);
        control.claim_ending().unwrap();
        assert!(control.stop());
        assert!(control.is_stopped());
        assert!(!control.stop());
        control.claim_ending().unwrap();
        assert!(download_stopped(&control.finish_track().unwrap_err()));
        assert!(download_stopped(&control.claim_ending().unwrap_err()));
    }

    #[test]
    fn adr_0124_m8_byte_fraction_and_update_limit() {
        let control = DownloadControl::default();
        let at = Instant::now();
        let bytes = |received, length| DownloadBytes { received, length };
        assert_eq!(bytes(50, Some(100)).fraction(), 0.5);
        assert_eq!(bytes(150, Some(100)).fraction(), 1.0);
        assert_eq!(bytes(50, None).fraction(), 0.0);
        assert_eq!(bytes(50, Some(0)).fraction(), 0.0);
        control.report(bytes(0, Some(1000)), at, false);
        control.report(bytes(5, Some(1000)), at + Duration::from_millis(100), false);
        assert_eq!(control.bytes(), Some(bytes(0, Some(1000))));
        control.report(
            bytes(10, Some(1000)),
            at + Duration::from_millis(101),
            false,
        );
        assert_eq!(control.bytes(), Some(bytes(10, Some(1000))));
        control.report(
            bytes(11, Some(1000)),
            at + Duration::from_millis(351),
            false,
        );
        assert_eq!(control.bytes(), Some(bytes(11, Some(1000))));
        control.report(bytes(12, Some(1000)), at + Duration::from_millis(352), true);
        assert_eq!(control.bytes(), Some(bytes(12, Some(1000))));
    }

    #[test]
    fn adr_0124_m8_stopped_download_removes_staging_without_network() {
        let root = tempfile::tempdir().unwrap();
        let cfg = DownloadConfig {
            music_dir: root.path().to_owned(),
            flac_path: Ok(None),
        };
        let track = Track {
            enclosure_url: Some("https://example.test/track.mp3".into()),
            enclosure_type: Some("audio/mpeg".into()),
            ..Track::default()
        };
        let control = DownloadControl::default();
        let mut folder = None;
        let error = download_track_with(&cfg, &track, &control, |_, path, observe| {
            folder = path.parent().map(Path::to_owned);
            fs::write(path, b"partial audio").unwrap();
            control.stop();
            assert_eq!(
                observe(musicindex_fetch::Progress {
                    received: 13,
                    length: Some(100)
                }),
                ControlFlow::Break(())
            );
            Err(musicindex_fetch::DownloadError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "stopped read timed out",
            )))
        })
        .unwrap_err()
        .context("queue worker");
        assert!(download_stopped(&error));
        assert!(!folder.unwrap().exists());
        assert!(!local_track_path(&cfg, &track, "mp3").exists());
    }
}

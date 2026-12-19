//! Player adapter boundary (ADR 0021).
//!
//! The session in `playback.rs` owns canonical now-playing state. A
//! `PlaybackDriver` is a thin executor that loads files, seeks, pauses, and
//! reports observed playback facts back to the session.

use std::path::Path;

use anyhow::Result;

use crate::config::{PlaybackConfig, PlaybackDriver as PlaybackDriverConfig};

/// The text before the path in the message of the mpv driver when mpv is missing. The playback
/// bar reads it after the error becomes a `CommandError::Playback` string.
pub(crate) const MPV_NOT_INSTALLED_PREFIX: &str = "Show player: mpv is not installed at ";

#[cfg(unix)]
pub mod mpv;
pub mod null;
pub(crate) mod test_sound;
pub(crate) mod tone;

#[cfg(unix)]
pub use mpv::MpvDriver;
pub use null::NullDriver;

/// The audio purpose of one driver instance (ADR 0068).
#[cfg(unix)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum PlaybackPurpose {
    Show,
    Audition,
}

#[cfg(unix)]
impl PlaybackPurpose {
    fn as_str(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Audition => "audition",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriverStatus {
    pub position_ms: u64,
    pub paused: bool,
    pub eof: bool,
    /// The file ended because mpv could not play it. The audition stops on it (ADR 0068).
    pub end_error: bool,
    pub error: Option<String>,
}

pub trait PlaybackDriver: Send + Sync {
    fn load(&self, path: &Path, start_ms: u64) -> Result<()>;
    fn seek(&self, position_ms: u64) -> Result<()>;
    fn pause(&self, paused: bool) -> Result<()>;
    fn stop(&self) -> Result<()>;
    fn poll(&self) -> Result<DriverStatus>;
    /// Releases this player after a failure or app shutdown (ADR 0068).
    fn shutdown(&self) -> Result<()> {
        self.stop()
    }
}

#[derive(Debug)]
pub enum ConfiguredPlaybackDriver {
    Null(NullDriver),
    #[cfg(unix)]
    Mpv(MpvDriver),
}

impl ConfiguredPlaybackDriver {
    /// Debug fixture adapter; construction remains lazy and sockets stay isolated.
    #[cfg(all(debug_assertions, unix))]
    pub(crate) fn from_config_in_directory(
        config: &PlaybackConfig,
        directory: std::path::PathBuf,
    ) -> Result<Self> {
        match config.driver {
            PlaybackDriverConfig::Null => Self::from_config(config),
            PlaybackDriverConfig::Mpv => MpvDriver::with_runtime_dir(
                config.mpv_path.clone().unwrap_or_else(|| "mpv".into()),
                directory,
            )
            .map(|driver| {
                Self::Mpv(driver.with_output(PlaybackPurpose::Show, config.audio_device.clone()))
            }),
        }
    }

    /// Makes a driver with its own runtime folder, so its mpv does not meet the mpv of
    /// the Show driver (ADR 0104 Decision 4). The test sound uses it.
    pub(crate) fn from_config_isolated(config: &PlaybackConfig, name: &str) -> Result<Self> {
        match config.driver {
            PlaybackDriverConfig::Null => Self::from_config(config),
            PlaybackDriverConfig::Mpv => {
                #[cfg(unix)]
                {
                    let mpv_path = config.mpv_path.clone().unwrap_or_else(|| "mpv".into());
                    MpvDriver::new_isolated(mpv_path, name).map(|driver| {
                        Self::Mpv(
                            driver.with_output(PlaybackPurpose::Show, config.audio_device.clone()),
                        )
                    })
                }
                #[cfg(not(unix))]
                {
                    let _ = name;
                    Err(anyhow::anyhow!(
                        "mpv playback driver requires Unix-domain sockets"
                    ))
                }
            }
        }
    }

    pub fn from_config(config: &PlaybackConfig) -> Result<Self> {
        match config.driver {
            PlaybackDriverConfig::Null => Ok(Self::Null(NullDriver::new())),
            PlaybackDriverConfig::Mpv => {
                #[cfg(unix)]
                {
                    let mpv_path = config.mpv_path.clone().unwrap_or_else(|| "mpv".into());
                    MpvDriver::new(mpv_path).map(|driver| {
                        Self::Mpv(
                            driver.with_output(PlaybackPurpose::Show, config.audio_device.clone()),
                        )
                    })
                }
                #[cfg(not(unix))]
                {
                    Err(anyhow::anyhow!(
                        "mpv playback driver requires Unix-domain sockets"
                    ))
                }
            }
        }
    }

    /// Makes a monitor player without a default output (ADR 0068).
    pub fn from_audition_config(config: &PlaybackConfig) -> Result<Self> {
        config
            .audio_device
            .as_deref()
            .filter(|device| names_one_output(device))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Audition needs an audio_device that names one output, such as \
                     pulse/SINK-NAME. The monitor player is unavailable."
                )
            })?;
        let driver = Self::from_config(config)?;
        #[cfg(unix)]
        if let Self::Mpv(driver) = driver {
            return Ok(Self::Mpv(driver.with_output(
                PlaybackPurpose::Audition,
                config.audio_device.clone(),
            )));
        }
        Ok(driver)
    }

    pub(crate) fn shutdown_for_maintenance(&self) -> Result<()> {
        match self {
            Self::Null(driver) => driver.stop(),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.shutdown_for_maintenance(),
        }
    }

    pub fn ping(&self) -> Result<()> {
        match self {
            Self::Null(_) => Ok(()),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.ping(),
        }
    }

    pub fn ping_version(&self) -> Result<Option<String>> {
        match self {
            Self::Null(_) => Ok(None),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.ping_version().map(Some),
        }
    }

    pub fn is_live_driver(&self) -> bool {
        match self {
            Self::Null(_) => false,
            #[cfg(unix)]
            Self::Mpv(_) => true,
        }
    }
}

/// True when an mpv device text names one output of one backend (ADR 0068).
/// `pulse`, `auto` and `alsa/default` select a default output, so they are refused.
fn names_one_output(device: &str) -> bool {
    let Some((backend, output)) = device.trim().split_once('/') else {
        return false;
    };
    !backend.is_empty() && backend != "auto" && !output.is_empty() && output != "default"
}

impl PlaybackDriver for ConfiguredPlaybackDriver {
    fn shutdown(&self) -> Result<()> {
        self.shutdown_for_maintenance()
    }

    fn load(&self, path: &Path, start_ms: u64) -> Result<()> {
        match self {
            Self::Null(driver) => driver.load(path, start_ms),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.load(path, start_ms),
        }
    }

    fn seek(&self, position_ms: u64) -> Result<()> {
        match self {
            Self::Null(driver) => driver.seek(position_ms),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.seek(position_ms),
        }
    }

    fn pause(&self, paused: bool) -> Result<()> {
        match self {
            Self::Null(driver) => driver.pause(paused),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.pause(paused),
        }
    }

    fn stop(&self) -> Result<()> {
        match self {
            Self::Null(driver) => driver.stop(),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.stop(),
        }
    }

    fn poll(&self) -> Result<DriverStatus> {
        match self {
            Self::Null(driver) => driver.poll(),
            #[cfg(unix)]
            Self::Mpv(driver) => driver.poll(),
        }
    }
}

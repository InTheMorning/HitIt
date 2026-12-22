use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::api::*;
use crate::audio_tags::{
    id3v24_edit_label_is_writable, split_license_list, AudioTags, Id3Field, Id3v24Edit,
};
use crate::musicbrainz::{
    MusicBrainzCandidate, MusicBrainzLookup, MusicBrainzRelationOwner, MusicBrainzUrlRelation,
};
use crate::rss::RssObservation;
use crate::track_compare::{compare_track_tags, ComparisonRow, ComparisonStatus};

// Constants

pub const ID3V24_FRAME_IDS: &[&str] = &[
    "AENC", "APIC", "ASPI", "COMM", "COMR", "ENCR", "EQU2", "ETCO", "GEOB", "GRID", "LINK", "MCDI",
    "MLLT", "OWNE", "PRIV", "PCNT", "POPM", "POSS", "RBUF", "RVA2", "RVRB", "SEEK", "SIGN", "SYLT",
    "SYTC", "TALB", "TBPM", "TCOM", "TCON", "TCOP", "TDEN", "TDLY", "TDOR", "TDRC", "TDRL", "TDTG",
    "TENC", "TEXT", "TFLT", "TIPL", "TIT1", "TIT2", "TIT3", "TKEY", "TLAN", "TLEN", "TMCL", "TMED",
    "TMOO", "TOAL", "TOFN", "TOLY", "TOPE", "TOWN", "TPE1", "TPE2", "TPE3", "TPE4", "TPOS", "TPRO",
    "TPUB", "TRCK", "TRSN", "TRSO", "TSOA", "TSOP", "TSOT", "TSRC", "TSSE", "TSST", "TXXX", "UFID",
    "USER", "USLT", "WCOM", "WCOP", "WOAF", "WOAR", "WOAS", "WORS", "WPAY", "WPUB", "WXXX",
];

pub const ID3V24_FRAME_GROUPS: &[(&str, &str)] = &[
    (
        "identification-release-structure",
        "Identification / release structure",
    ),
    ("people-credits", "People / credits"),
    (
        "descriptive-technical-rights-text",
        "Descriptive / technical / rights text",
    ),
    ("url-link-frames", "URL link frames"),
    (
        "lyrics-comments-artwork-user-facing-content",
        "Lyrics / comments / artwork / user-facing content",
    ),
    (
        "identity-linking-private-registration",
        "Identity / linking / private / registration",
    ),
    (
        "timing-seeking-audio-analysis-playback-control",
        "Timing / seeking / audio-analysis / playback-control",
    ),
    (
        "music-disc-acquisition-commerce",
        "Music-disc / acquisition / commerce",
    ),
];

pub const MUSICINDEX_METADATA_SOURCE: &str = "musicindex";
pub const MUSICINDEX_VALUE_ROUTES_FIELD: &str = "Value Routes";
pub const PODCAST_VALUE_ROUTES_FRAME: &str = "TXXX:Podcast Value Routes";
pub const PODCAST_VALUE_ROUTES_CUSTOM_KEY: &str = "Podcast Value Routes";
pub const MUSICINDEX_PAYMENT_ROUTES_ABSENT_FACT_KEY: &str = "payment_routes_absent";

// Types

#[derive(Clone, Debug)]
pub struct ImageBytes {
    pub data: Vec<u8>,
    pub mime_type: String,
}

#[derive(Clone, Debug)]
pub struct TrackContext {
    pub track: Track,
    pub feed: Option<Feed>,
    pub rss_observation: Option<Arc<RssObservation>>,
    pub observation_receipts: Vec<crate::provider_observation::ObservationReceipt>,
    pub provider_state: crate::provider_observation::ProviderTrackState,
    /// ADR 0080 Decision 3: the titles of the confirmed labels of the feed,
    /// in their RSS sequence. A Library context reads them from the stored
    /// `feed_publisher_relationships` rows. An Index context reads them from
    /// the `publisher` entries of a feed response. A context with no stored
    /// relationship has none.
    pub confirmed_labels: Vec<String>,
}

impl TrackContext {
    pub fn new(track: Track, feed: Option<Feed>) -> Self {
        Self {
            track,
            feed,
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
        }
    }

    /// Returns the feed address of this context's feed.
    ///
    /// The result is `None` when this context has no feed, or when the
    /// feed's `feed_url` is empty (ADR 0075 packet 046). `api::Track` has no
    /// `feed_url` field of its own; a caller with a fetched feed reads the
    /// address here instead.
    #[must_use]
    pub fn feed_url(&self) -> Option<&str> {
        self.feed
            .as_ref()
            .and_then(|feed| feed.feed_url.as_deref())
            .filter(|url| !url.is_empty())
    }
}

#[derive(Clone, Debug)]
pub struct TagCompareResult {
    pub path: String,
    pub rows: Vec<ComparisonRow>,
    pub file_image: Option<ImageBytes>,
    pub contributors: Vec<Contributor>,
    pub value_routes: Vec<PaymentRoute>,
    pub id3_fields: Vec<Id3Field>,
    pub total_tracks: Option<String>,
    pub format: Option<crate::audio_format::AudioFormat>,
}

#[derive(Clone, Debug)]
pub struct MusicBrainzLookupResult {
    pub lookup: MusicBrainzLookup,
    pub image: Option<ImageBytes>,
}

#[derive(Clone, Debug)]
pub struct AlignedCompareRow {
    pub row_id: String,
    pub field: String,
    pub rss_value: Option<String>,
    pub id3_value: Option<String>,
    pub id3_frame: Option<String>,
    pub musicbrainz_value: Option<String>,
    pub musicbrainz_key: Option<String>,
    pub id3_status: ComparisonStatus,
    pub musicbrainz_status: ComparisonStatus,
}

#[derive(Clone, Debug)]
pub struct PendingId3Edit {
    pub field: String,
    pub frame: String,
    pub value: String,
    pub source: MetadataColumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetadataColumn {
    Rss,
    MusicBrainz,
}

#[derive(Clone, Debug)]
pub struct MetadataDragValue {
    pub row_id: String,
    pub field: String,
    pub frame: String,
    pub target_existing_value: Option<String>,
    pub value: String,
    pub source: MetadataColumn,
}

#[derive(Clone, Debug)]
pub struct MetadataGroupRow {
    pub key: Option<String>,
    pub label: String,
    pub expanded: bool,
    pub unused_count: usize,
}

#[derive(Clone, Debug)]
pub enum MetadataGridRow {
    Group(MetadataGroupRow),
    Data(AlignedCompareRow),
}

#[derive(Clone, Debug)]
pub struct WoarMetadataUrl {
    pub rss_value: Option<String>,
    pub rss_compare_value: Option<String>,
    pub id3_value: Option<String>,
    pub id3_compare_value: Option<String>,
    pub musicbrainz_value: Option<String>,
    pub musicbrainz_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id3FrameVersion {
    V22,
    V23Only,
    V24Only,
    V23V24,
    Unknown,
}

// Track/Feed helpers

pub fn compare_track_rows(
    track: &Track,
    feed: Option<&Feed>,
    tags: &crate::audio_tags::AudioTags,
) -> Vec<ComparisonRow> {
    let mut rows = compare_track_tags(track, tags);
    sanitize_comparison_rows(&mut rows);

    push_compare_row(&mut rows, "RSS track guid", track.track_guid.clone(), None);
    push_compare_row(
        &mut rows,
        "RSS feed guid",
        track
            .feed_guid
            .clone()
            .or_else(|| feed.and_then(|feed| feed.feed_guid.clone())),
        None,
    );
    push_compare_row(&mut rows, "Nostr handle", track_nostr(track), None);
    push_compare_row(&mut rows, "Website", track_website(track), None);
    push_compare_row(&mut rows, "Funding", track_funding(track), None);
    // ADR 0080 Decision 11: the rows show the license that the writer writes.
    let (license_url, license_name) = resolved_license(track, feed);
    push_compare_row(&mut rows, "License URL", license_url, None);
    push_compare_row(&mut rows, "License name", license_name, None);
    // ADR 0080 Decision 13: the row shows the code that the writer writes.
    push_compare_row(&mut rows, "Language", resolved_language(track, feed), None);
    let release_date = track_release_pubdate(track).or_else(|| feed.and_then(feed_release_pubdate));
    push_compare_row(&mut rows, "Release date", release_date.clone(), None);
    push_compare_row(
        &mut rows,
        "Duration",
        track.duration_secs.map(fmt_dur),
        None,
    );
    push_compare_row(&mut rows, "Artwork", artwork_url(track, feed), None);
    // ADR 0080 Decision 9: the broadcast producers read this URL from a
    // text frame, apart from the embedded picture of the "Artwork" row
    // above. The row shows the value that the writer writes (Decision 3).
    // The "Artwork" row still shows an invalid URL.
    push_compare_row(
        &mut rows,
        "Podcast Image",
        artwork_url(track, feed).and_then(|url| valid_musicindex_image_url(&url)),
        None,
    );
    push_compare_row(
        &mut rows,
        "Source format",
        track.enclosure_type.clone(),
        None,
    );

    if let Some(feed) = feed {
        push_if_differs(
            &mut rows,
            "RSS item pubdate",
            track_release_pubdate(track),
            release_date,
        );
        push_if_differs(
            &mut rows,
            "RSS feed nostr handle",
            feed_nostr(feed),
            track_nostr(track),
        );
        // ADR 0080 Decision 2: the channel website compares against its own
        // frame (`WOAR`), so this row shows even when it equals the item's
        // page (`WOAF`).
        push_compare_row(&mut rows, "RSS feed website", feed_website(feed), None);
        // ADR 0080 Decision 10: the channel funding link has its own row.
        push_compare_row(&mut rows, "RSS feed funding", feed_funding(feed), None);
    }

    rows
}

pub fn push_if_differs(
    rows: &mut Vec<ComparisonRow>,
    field: &'static str,
    feed_value: Option<String>,
    track_value: Option<String>,
) {
    if normalized_source_value(feed_value.as_deref())
        != normalized_source_value(track_value.as_deref())
    {
        push_compare_row(rows, field, feed_value, None);
    }
}

pub fn push_compare_row(
    rows: &mut Vec<ComparisonRow>,
    field: &'static str,
    source_value: Option<String>,
    tag_value: Option<String>,
) {
    let source_value = drop_placeholder_source_text(source_value);
    if normalized_compare_value(source_value.as_deref()).is_some()
        || normalized_compare_value(tag_value.as_deref()).is_some()
    {
        let status = compare_id3_field_values(field, source_value.as_deref(), tag_value.as_deref());
        rows.push(ComparisonRow {
            field,
            source_value,
            tag_value,
            status,
        });
    }
}

fn sanitize_comparison_rows(rows: &mut Vec<ComparisonRow>) {
    for row in rows.iter_mut() {
        row.source_value = drop_placeholder_source_text(row.source_value.take());
        row.status = compare_id3_field_values(
            row.field,
            row.source_value.as_deref(),
            row.tag_value.as_deref(),
        );
    }
    rows.retain(|row| {
        normalized_compare_value(row.source_value.as_deref()).is_some()
            || normalized_compare_value(row.tag_value.as_deref()).is_some()
    });
}

pub fn track_nostr(track: &Track) -> Option<String> {
    nostr_from_ids(track.source_ids.as_deref())
}

pub fn feed_nostr(feed: &Feed) -> Option<String> {
    nostr_from_ids(feed.source_ids.as_deref())
}

pub fn nostr_from_ids(ids: Option<&[SourceEntityId]>) -> Option<String> {
    ids?.iter().find_map(|id| {
        if id.scheme.as_deref() == Some("nostr_npub") {
            id.value.clone()
        } else {
            None
        }
    })
}

pub fn track_website(track: &Track) -> Option<String> {
    website_from_links(track.source_links.as_deref())
}

pub fn feed_website(feed: &Feed) -> Option<String> {
    website_from_links(feed.source_links.as_deref())
}

pub fn track_transcript_url(track: &Track) -> Option<String> {
    transcript_from_links(track.source_links.as_deref())
}

pub fn track_artwork_url(track_context: &TrackContext) -> Option<String> {
    artwork_url(&track_context.track, track_context.feed.as_ref())
}

pub fn artwork_url(track: &Track, feed: Option<&Feed>) -> Option<String> {
    track
        .image_url
        .clone()
        .or_else(|| feed.and_then(|feed| feed.image_url.clone()))
}

/// The read value of the first `website` or `web_page` row whose URL gives
/// a read value. Stophammer ADR 0054 §4a owns the read rule, and the shared
/// parser applies it (musicindex ADR 0101 R-FEED-1 items 2 and 3). A row
/// whose URL gives no read value is skipped.
pub fn website_from_links(links: Option<&[SourceEntityLink]>) -> Option<String> {
    links?.iter().find_map(|link| {
        let link_type = link.link_type.as_deref()?;
        if link_type == "website" || link_type == "web_page" {
            web_link_read_value(link.url.as_deref()?)
        } else {
            None
        }
    })
}

/// The read value of a website link, a web page link or a live item link
/// (stophammer ADR 0054 §4a, through the shared parser). `None` means that
/// the value is not a web link, and the app writes no frame for it.
pub fn web_link_read_value(raw: &str) -> Option<String> {
    stophammer_parser::web_link_for_read(raw).0
}

/// The value of each other URL field when it is an `http` or `https` URL
/// (stophammer ADR 0054 §4, through the shared parser). HitIt trims the
/// value first. An empty value gives `None`.
pub fn web_url_value(raw: &str) -> Option<String> {
    let url = raw.trim();
    if url.is_empty() {
        return None;
    }
    stophammer_parser::web_url_or_none(Some(url))
}

/// ADR 0080 Decision 10: the first `funding` row whose URL is an `http` or
/// `https` URL (`web_url_value`). A row with a null URL, or with another
/// scheme, is skipped. The label never enters the value.
pub fn funding_url_from_links(links: Option<&[SourceEntityLink]>) -> Option<String> {
    links?.iter().find_map(|link| {
        if link.link_type.as_deref() != Some("funding") {
            return None;
        }
        web_url_value(link.url.as_deref()?)
    })
}

pub fn track_funding(track: &Track) -> Option<String> {
    funding_url_from_links(track.source_links.as_deref())
}

pub fn feed_funding(feed: &Feed) -> Option<String> {
    funding_url_from_links(feed.source_links.as_deref())
}

pub use crate::audio_tags::{LICENSE_LIST_FRAME, LICENSE_NAME_FRAME, LICENSE_URL_FRAME};

/// ADR 0080 Decision 11: a license URL goes into a frame only when it is
/// an `http` or `https` URL (`web_url_value`). The label never enters the
/// value.
pub fn valid_license_url(value: &str) -> Option<String> {
    web_url_value(value)
}

/// ADR 0080 Decision 11: the RSS license is the `podcast:license` of the
/// item, otherwise the `podcast:license` of the channel. The pair is the
/// valid URL and the text. An item that states a license, even with no URL,
/// does not take the URL of the channel license.
pub fn resolved_license(track: &Track, feed: Option<&Feed>) -> (Option<String>, Option<String>) {
    let item_text = drop_placeholder_source_text(track.license_text.clone());
    let item_url = track
        .license_url
        .clone()
        .filter(|url| !url.trim().is_empty());
    let (url, text) = if item_url.is_some() || item_text.is_some() {
        (item_url, item_text)
    } else {
        feed.map_or((None, None), |feed| {
            (
                feed.license_url
                    .clone()
                    .filter(|url| !url.trim().is_empty()),
                drop_placeholder_source_text(feed.license_text.clone()),
            )
        })
    };
    (url.as_deref().and_then(valid_license_url), text)
}

/// ADR 0080 Decision 13: a file holds one language in `TLAN`, as an ISO
/// 639-2 code. The item language wins. The channel language is the fallback.
/// A value that gives no code does not block the next value. The source text
/// stays in the database.
pub fn resolved_language(track: &Track, feed: Option<&Feed>) -> Option<String> {
    let code = |value: &Option<String>| {
        drop_placeholder_source_text(value.clone())
            .as_deref()
            .and_then(crate::language_code::language_code_for_tag)
    };
    code(&track.language).or_else(|| feed.and_then(|feed| code(&feed.language)))
}

pub fn transcript_from_links(links: Option<&[SourceEntityLink]>) -> Option<String> {
    links?.iter().find_map(|link| {
        let url = link.url.as_deref()?;
        let link_type = link
            .link_type
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let path = link
            .extraction_path
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if link_type.contains("transcript")
            || link_type.contains("caption")
            || link_type.contains("subtitle")
            || path.contains("transcript")
            || transcript_url_extension(url)
        {
            Some(url.to_string())
        } else {
            None
        }
    })
}

fn transcript_url_extension(url: &str) -> bool {
    let path = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    [".srt", ".vtt", ".lrc", ".sub", ".sbv", ".ttml", ".dfxp"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

/// Extraction paths that prove a MusicIndex `release_date` claim names the
/// track itself, and not its feed (ADR 0075 Track release dates, packet
/// 049). No path earns a place here today. A track's `source_release_claims`
/// can hold a copy of its feed's claims (see `track_with_feed_defaults`), so
/// this function must not accept an unproven path just because the claim
/// sits on the track. Add a path only with confirmed evidence that it names
/// the track.
const TRACK_RELEASE_DATE_PROVEN_PATHS: &[&str] = &[];

/// Extraction paths that prove a MusicIndex `release_date` claim states the
/// feed's own release date, and not a build date or an oldest-item date
/// (ADR 0075 Feed release-date evidence, packet 049). No path earns a place
/// here today. The known paths `feed.pub_date` and `oldest_item.pub_date`
/// stay out: `feed.pub_date` is a publication date, and an oldest-item date
/// is not a release date. A claim type alone does not prove release-date
/// meaning. Add a path only with confirmed evidence that it proves a release
/// date.
const FEED_RELEASE_DATE_PROVEN_PATHS: &[&str] = &[];

/// The track's own release date, proven by its own `pub_date` or by a
/// `release_date` claim with a path that names the track (ADR 0075 packet
/// 049).
pub fn track_release_pubdate(track: &Track) -> Option<String> {
    release_pubdate_from_claims(
        track.source_release_claims.as_deref(),
        TRACK_RELEASE_DATE_PROVEN_PATHS,
    )
    .or_else(|| track.pub_date.and_then(fmt_tag_date))
}

/// The feed's own release date, proven by a `release_date` claim with a
/// path that names the feed (ADR 0075 packet 049). `Feed::release_date` and
/// `Feed::oldest_item_at` stay in the evidence store, but this function no
/// longer reads them here: neither field proves a release date, and the
/// earliest track publication date is an oldest-item date, not a release
/// date.
pub fn feed_release_pubdate(feed: &Feed) -> Option<String> {
    release_pubdate_from_claims(
        feed.source_release_claims.as_deref(),
        FEED_RELEASE_DATE_PROVEN_PATHS,
    )
}

/// Extraction paths that prove a MusicIndex `release_date` claim states the
/// feed's own publication date (ADR 0075 packet 050, operator decision
/// D50-1, accepted 2026-09-30). Stophammer fixed the `lastBuildDate`
/// substitution that caused the accepted rule of 2026-09-20 to reject this
/// path; its refresh pass of 2026-09-24 and its replay of 2026-09-25 sent
/// each feed body again. A claim with the path `oldest_item.pub_date` never
/// proves a publication date, and it stays off this list: `feed_release_pubdate`
/// above is the release-date reader, and this list is its own, separate
/// list for a different field.
const FEED_PUBLICATION_DATE_PROVEN_PATHS: &[&str] = &["feed.pub_date"];

/// The provider that supplied a feed's own publication date: the fresh RSS
/// channel `pubDate`, or a MusicIndex `release_date` claim with the path
/// `feed.pub_date` (ADR 0075 packet 050, operator decision D50-1).
pub fn feed_publication_pubdate(feed: &Feed) -> Option<(String, &'static str)> {
    feed_publication_date_from_parts(
        feed.channel_pub_date,
        find_release_date_claim(
            feed.source_release_claims.as_deref(),
            FEED_PUBLICATION_DATE_PROVEN_PATHS,
        ),
    )
}

/// The feed's own publication date, built from its two possible sources
/// (ADR 0075 packet 050, operator decision D50-1). The RSS channel
/// `pubDate` wins when present; else the raw value of a `release_date`
/// claim with the path `feed.pub_date` supplies it. `None` when neither
/// source has a value. This is a publication date; it is never a release
/// date, and `feed_release_pubdate` stays the sole release-date reader.
pub fn feed_publication_date_from_parts(
    channel_pub_date: Option<i64>,
    release_date_claim_value: Option<&str>,
) -> Option<(String, &'static str)> {
    if let Some(date) = channel_pub_date.and_then(fmt_date) {
        return Some((date, "RSS"));
    }
    release_date_claim_value.map(|value| (format_release_claim_value(value), "Music Index"))
}

fn explicit_metadata_value(explicit: bool) -> Option<String> {
    explicit.then(|| "Yes".to_string())
}

/// The track's own release date. ADR 0075 section 4: a feed fact never
/// becomes a track assertion, so this function does not fall back to
/// `feed_release_pubdate`. A track with no proven date of its own has no
/// release date here, even when its feed has one.
pub fn musicindex_release_date(track_context: &TrackContext) -> Option<String> {
    track_release_pubdate(&track_context.track)
}

/// Finds a `release_date` claim whose extraction path is in `proven_paths`
/// (ADR 0075 Feed release-date evidence, packet 049), and returns its raw,
/// unformatted value. A claim with no path, or with a path outside the
/// proven set, is not a match: a claim type alone does not prove
/// release-date meaning.
fn find_release_date_claim<'a>(
    claims: Option<&'a [SourceReleaseClaim]>,
    proven_paths: &[&str],
) -> Option<&'a str> {
    claims?.iter().find_map(|claim| {
        if claim.claim_type.as_deref() != Some("release_date") {
            return None;
        }
        let path = claim.extraction_path.as_deref()?;
        if !proven_paths.contains(&path) {
            return None;
        }
        claim.claim_value.as_deref()
    })
}

/// Formats a `release_date` claim's raw value: a value that parses as a
/// Unix instant formats as a date, and any other text stays as its own
/// value (ADR 0075 packet 049).
fn format_release_claim_value(value: &str) -> String {
    value
        .parse::<i64>()
        .ok()
        .and_then(fmt_date)
        .unwrap_or_else(|| value.to_string())
}

/// A `release_date` claim value, read only when the claim carries an
/// extraction path in `proven_paths` (ADR 0075 Feed release-date evidence,
/// packet 049). A claim with no path, or with a path outside the proven
/// set, gives no value: a claim type alone does not prove release-date
/// meaning.
pub fn release_pubdate_from_claims(
    claims: Option<&[SourceReleaseClaim]>,
    proven_paths: &[&str],
) -> Option<String> {
    find_release_date_claim(claims, proven_paths).map(|value| {
        value
            .parse::<i64>()
            .ok()
            .and_then(fmt_tag_date)
            .unwrap_or_else(|| value.to_string())
    })
}

pub fn normalized_compare_value(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

pub(crate) fn source_text_missing(value: Option<&str>) -> bool {
    value.is_none_or(source_text_is_placeholder)
}

pub(crate) fn drop_placeholder_source_text(value: Option<String>) -> Option<String> {
    value.filter(|value| !source_text_missing(Some(value.as_str())))
}

pub(crate) fn sanitize_track_context_source_text(context: &mut TrackContext) {
    sanitize_track_source_text(&mut context.track);
    if let Some(feed) = &mut context.feed {
        sanitize_feed_source_text(feed);
    }
}

pub(crate) fn sanitize_track_source_text(track: &mut Track) {
    track.feed_title = drop_placeholder_source_text(track.feed_title.take());
    track.title = drop_placeholder_source_text(track.title.take());
    track.description = drop_placeholder_source_text(track.description.take());
    track.enclosure_url = drop_placeholder_source_text(track.enclosure_url.take());
    track.enclosure_type = drop_placeholder_source_text(track.enclosure_type.take());
    track.image_url = drop_placeholder_source_text(track.image_url.take());
    track.track_artist = drop_placeholder_source_text(track.track_artist.take());
    track.release_artist = drop_placeholder_source_text(track.release_artist.take());
    track.publisher_text = drop_placeholder_source_text(track.publisher_text.take());
    sanitize_source_links(track.source_links.as_mut());
    sanitize_source_ids(track.source_ids.as_mut());
    sanitize_source_release_claims(track.source_release_claims.as_mut());
    sanitize_source_contributors(track.source_contributors.as_mut());
}

pub(crate) fn sanitize_feed_source_text(feed: &mut Feed) {
    feed.title = drop_placeholder_source_text(feed.title.take());
    feed.feed_url = drop_placeholder_source_text(feed.feed_url.take());
    feed.release_artist = drop_placeholder_source_text(feed.release_artist.take());
    feed.release_artist_sort = drop_placeholder_source_text(feed.release_artist_sort.take());
    feed.raw_medium = drop_placeholder_source_text(feed.raw_medium.take());
    feed.release_kind = drop_placeholder_source_text(feed.release_kind.take());
    feed.publisher_text = drop_placeholder_source_text(feed.publisher_text.take());
    feed.language = drop_placeholder_source_text(feed.language.take());
    feed.description = drop_placeholder_source_text(feed.description.take());
    feed.image_url = drop_placeholder_source_text(feed.image_url.take());
    sanitize_source_links(feed.source_links.as_mut());
    sanitize_source_ids(feed.source_ids.as_mut());
    sanitize_source_release_claims(feed.source_release_claims.as_mut());
    sanitize_source_contributors(feed.source_contributors.as_mut());
    if let Some(tracks) = &mut feed.tracks {
        for track in tracks {
            sanitize_track_source_text(track);
        }
    }
}

fn sanitize_source_links(links: Option<&mut Vec<SourceEntityLink>>) {
    let Some(links) = links else {
        return;
    };
    for link in links.iter_mut() {
        link.url = drop_placeholder_source_text(link.url.take());
    }
    links.retain(|link| link.url.is_some());
}

fn sanitize_source_ids(ids: Option<&mut Vec<SourceEntityId>>) {
    let Some(ids) = ids else {
        return;
    };
    for id in ids.iter_mut() {
        id.value = drop_placeholder_source_text(id.value.take());
    }
}

fn sanitize_source_release_claims(claims: Option<&mut Vec<SourceReleaseClaim>>) {
    let Some(claims) = claims else {
        return;
    };
    for claim in claims.iter_mut() {
        claim.claim_value = drop_placeholder_source_text(claim.claim_value.take());
    }
}

fn sanitize_source_contributors(contributors: Option<&mut Vec<Contributor>>) {
    let Some(contributors) = contributors else {
        return;
    };
    for contributor in contributors.iter_mut() {
        contributor.name = drop_placeholder_source_text(contributor.name.take());
        contributor.role = drop_placeholder_source_text(contributor.role.take());
        contributor.href = drop_placeholder_source_text(contributor.href.take());
        contributor.img = drop_placeholder_source_text(contributor.img.take());
        contributor.npub = drop_placeholder_source_text(contributor.npub.take());
        contributor.group_name = drop_placeholder_source_text(contributor.group_name.take());
    }
    contributors.retain(|contributor| contributor.name.is_some());
}

pub(crate) fn source_text_is_placeholder(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return true;
    }

    let scan = source_placeholder_scan(trimmed);
    scan.residual_text.is_empty()
        && (scan.placeholder_count >= 3 || scan.saw_ellipsis || scan.saw_markup_or_entity)
}

fn source_placeholder_char(ch: char) -> bool {
    matches!(ch, '.' | '\u{2026}')
}

#[derive(Debug, Default)]
struct SourcePlaceholderScan {
    residual_text: String,
    placeholder_count: usize,
    saw_ellipsis: bool,
    saw_markup_or_entity: bool,
}

fn source_placeholder_scan(value: &str) -> SourcePlaceholderScan {
    let mut rest = value;
    let mut scan = SourcePlaceholderScan::default();
    while !rest.is_empty() {
        if let Some(consumed) = placeholder_entity_len(rest) {
            scan.saw_markup_or_entity = true;
            if rest[..consumed].to_ascii_lowercase().contains("hellip")
                || rest[..consumed].contains("8230")
                || rest[..consumed].to_ascii_lowercase().contains("2026")
                || rest[..consumed].to_ascii_lowercase().contains("mldr")
            {
                scan.saw_ellipsis = true;
                scan.placeholder_count += 1;
            }
            rest = &rest[consumed..];
            continue;
        }

        let Some(ch) = rest.chars().next() else {
            break;
        };
        if ch.is_whitespace() || source_ignorable_format_char(ch) {
            rest = &rest[ch.len_utf8()..];
            continue;
        }
        if source_placeholder_char(ch) {
            scan.placeholder_count += 1;
            scan.saw_ellipsis |= ch == '\u{2026}';
            rest = &rest[ch.len_utf8()..];
            continue;
        }
        if let Some(consumed) = placeholder_markup_len(rest) {
            scan.saw_markup_or_entity = true;
            rest = &rest[consumed..];
            continue;
        }
        scan.residual_text.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    scan
}

fn source_ignorable_format_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{00A0}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}'
    )
}

fn placeholder_entity_len(value: &str) -> Option<usize> {
    const PLACEHOLDER_ENTITIES: &[&str] = &[
        "&hellip;", "&mldr;", "&#8230;", "&#x2026;", "&nbsp;", "&#160;", "&#xa0;", "&#x00a0;",
    ];
    let value = value.to_ascii_lowercase();
    PLACEHOLDER_ENTITIES
        .iter()
        .find(|entity| value.starts_with(**entity))
        .map(|entity| entity.len())
}

fn placeholder_markup_len(value: &str) -> Option<usize> {
    const PLACEHOLDER_MARKUP: &[&str] = &[
        "<p>", "</p>", "<br>", "<br/>", "<br />", "<div>", "</div>", "<span>", "</span>",
    ];
    let value = value.to_ascii_lowercase();
    PLACEHOLDER_MARKUP
        .iter()
        .find(|markup| value.starts_with(**markup))
        .map(|markup| markup.len())
}

fn normalized_source_value(value: Option<&str>) -> Option<String> {
    normalized_compare_value(value).filter(|value| !source_text_missing(Some(value.as_str())))
}

// MusicBrainz helpers

pub fn musicbrainz_release_summary(candidate: &MusicBrainzCandidate) -> String {
    let mut parts = Vec::new();
    if let Some(country) = &candidate.country {
        parts.push(country.clone());
    }
    if let Some(format) = &candidate.format {
        parts.push(format.clone());
    }
    if let Some(tracks) = candidate.total_tracks {
        parts.push(format!("{tracks} tracks"));
    }

    let mut value = if parts.is_empty() {
        candidate
            .release_title
            .clone()
            .unwrap_or_else(|| candidate.title.clone())
    } else {
        parts.join(" - ")
    };

    if let Some(date) = &candidate.release_date {
        value.push_str(&format!(" ({date})"));
    }
    value
}

pub fn musicbrainz_release_option_label(candidate: &MusicBrainzCandidate) -> String {
    let release = candidate
        .release_title
        .clone()
        .unwrap_or_else(|| candidate.title.clone());
    format!("{} - {}", musicbrainz_release_summary(candidate), release)
}

pub fn musicbrainz_subtitle(
    frame_musicbrainz_selected: usize,
    result: &MusicBrainzLookupResult,
    candidate: &MusicBrainzCandidate,
) -> String {
    let rank = if result
        .lookup
        .candidates
        .get(frame_musicbrainz_selected)
        .is_some()
    {
        frame_musicbrainz_selected + 1
    } else {
        1
    };
    let score = if let Some(musicbrainz_score) = candidate.musicbrainz_score {
        format!(
            "Best: #{} · {}% local · {} MB",
            rank, candidate.similarity_score, musicbrainz_score
        )
    } else {
        format!("Best: #{} · {}% local", rank, candidate.similarity_score)
    };
    if let Some(release_id) = &candidate.release_id {
        format!("{score} · {release_id}")
    } else {
        format!("{score} · {}", candidate.recording_id)
    }
}

// Metadata grid/rows

pub fn expand_woar_metadata_rows(rows: Vec<MetadataGridRow>) -> Vec<MetadataGridRow> {
    rows.into_iter()
        .flat_map(|row| match row {
            MetadataGridRow::Data(row)
                if row.id3_frame.as_deref().map(id3_frame_base) == Some("WOAR") =>
            {
                let urls = woar_metadata_urls(&row);
                if urls.is_empty() {
                    vec![MetadataGridRow::Data(row)]
                } else {
                    urls.into_iter()
                        .enumerate()
                        .map(|(index, url)| {
                            let label = if index == 0 {
                                row.field.clone()
                            } else {
                                format!("{} {}", row.field, index + 1)
                            };
                            MetadataGridRow::Data(AlignedCompareRow {
                                row_id: compare_row_id(&label),
                                field: label,
                                rss_value: url.rss_value,
                                id3_value: url.id3_value,
                                id3_frame: Some("WOAR".into()),
                                musicbrainz_value: url.musicbrainz_value,
                                musicbrainz_key: url.musicbrainz_key,
                                id3_status: compare_optional_values(
                                    url.rss_compare_value.as_deref(),
                                    url.id3_compare_value.as_deref(),
                                ),
                                musicbrainz_status: ComparisonStatus::MissingSource,
                            })
                        })
                        .collect()
                }
            }
            row => vec![row],
        })
        .collect()
}

pub fn woar_metadata_urls(row: &AlignedCompareRow) -> Vec<WoarMetadataUrl> {
    let mut seen = BTreeSet::new();
    let mut urls = Vec::new();
    add_woar_source_urls(
        &mut urls,
        &mut seen,
        row.rss_value.as_deref(),
        MetadataColumn::Rss,
        row.musicbrainz_key.clone(),
    );
    add_woar_source_urls(
        &mut urls,
        &mut seen,
        row.musicbrainz_value.as_deref(),
        MetadataColumn::MusicBrainz,
        row.musicbrainz_key.clone(),
    );
    add_woar_id3_urls(&mut urls, &mut seen, row.id3_value.as_deref());
    urls
}

pub fn add_woar_source_urls(
    urls: &mut Vec<WoarMetadataUrl>,
    seen: &mut BTreeSet<String>,
    value: Option<&str>,
    source: MetadataColumn,
    musicbrainz_key: Option<String>,
) {
    let Some(value) = value else {
        return;
    };
    for url in split_joined_metadata_values(value) {
        let key = url.to_ascii_lowercase();
        if seen.insert(key) {
            urls.push(WoarMetadataUrl {
                rss_value: (source == MetadataColumn::Rss).then(|| url.clone()),
                rss_compare_value: (source == MetadataColumn::Rss).then(|| url.clone()),
                id3_value: None,
                id3_compare_value: None,
                musicbrainz_value: (source == MetadataColumn::MusicBrainz).then(|| url.clone()),
                musicbrainz_key: (source == MetadataColumn::MusicBrainz)
                    .then(|| musicbrainz_key.clone())
                    .flatten(),
            });
        }
    }
}

pub fn add_woar_id3_urls(
    urls: &mut Vec<WoarMetadataUrl>,
    seen: &mut BTreeSet<String>,
    value: Option<&str>,
) {
    let Some(value) = value else {
        return;
    };
    for url in split_joined_metadata_values(value) {
        let compare_url = embedded_url(&url).unwrap_or_else(|| url.clone());
        let key = compare_url.to_ascii_lowercase();
        if let Some(existing) = urls.iter_mut().find(|entry| {
            entry
                .rss_compare_value
                .as_ref()
                .or(entry.musicbrainz_value.as_ref())
                .is_some_and(|source_url| source_url.eq_ignore_ascii_case(&compare_url))
        }) {
            existing.id3_value = Some(url.clone());
            existing.id3_compare_value = Some(compare_url);
        } else if seen.insert(key) {
            urls.push(WoarMetadataUrl {
                rss_value: None,
                rss_compare_value: None,
                id3_value: Some(url.clone()),
                id3_compare_value: Some(compare_url),
                musicbrainz_value: None,
                musicbrainz_key: None,
            });
        }
    }
}

pub fn embedded_url(value: &str) -> Option<String> {
    if let Some(start) = value.find("https://").or_else(|| value.find("http://")) {
        let url = value[start..]
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches([')', ',', ';'])
            .to_string();
        if !url.is_empty() {
            return Some(url);
        }
    }
    // RSS sometimes lists URLs without a scheme (e.g. "www.example.com"). The
    // WOAR auto-populator wraps those as `download for free (url, forward): www…`,
    // so on read-back we still want to recover the raw host so it matches the
    // RSS-supplied value when the wrapped frame is the only thing in the file.
    if let Some((_, rest)) = value.split_once(": ") {
        let candidate = rest
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches([')', ',', ';']);
        if candidate.starts_with("www.") {
            return Some(candidate.to_string());
        }
    }
    None
}

pub fn row_contains_multiple_urls(row: &AlignedCompareRow) -> bool {
    [
        row.rss_value.as_deref(),
        row.id3_value.as_deref(),
        row.musicbrainz_value.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| split_joined_metadata_values(value).len() > 1)
}

pub fn split_joined_metadata_values(value: &str) -> Vec<String> {
    value
        .split('·')
        .filter_map(|part| normalized_compare_value(Some(part)))
        .collect()
}

pub fn auto_populated_pending_id3_edits(
    rows: &[MetadataGridRow],
    explicit: &BTreeMap<String, PendingId3Edit>,
    suppressed: &BTreeSet<String>,
    format: Option<crate::audio_format::AudioFormat>,
) -> BTreeMap<String, PendingId3Edit> {
    use crate::audio_format::AudioFormat;
    let non_mp3 = matches!(format, Some(f) if f != AudioFormat::Mp3);
    let target_for = |frame: &str| -> String {
        if let Some(format) = format.filter(|f| *f != AudioFormat::Mp3) {
            if let Some(dest) = frame_destination_for_format(frame, format) {
                return dest;
            }
        }
        pending_id3_target_key(frame)
    };
    let frame_writable_in_format = |frame: &str| -> bool {
        match format {
            Some(format) if format != AudioFormat::Mp3 => {
                frame_destination_for_format(frame, format).is_some()
            }
            _ => true,
        }
    };

    // Pre-pass: which destinations does the file already populate? On non-MP3
    // formats sibling frames collapse onto the same destination (TYER → DATE,
    // shared with TDRC), so once one is filled we shouldn't auto-stage the
    // other from the same source.
    let mut populated_destinations: BTreeSet<String> = BTreeSet::new();
    if non_mp3 {
        for row in rows {
            if let MetadataGridRow::Data(row) = row {
                if normalized_compare_value(row.id3_value.as_deref()).is_some() {
                    if let Some(frame) = row.id3_frame.as_deref() {
                        populated_destinations.insert(target_for(frame));
                    }
                }
            }
        }
    }

    let mut pending = explicit.clone();
    for row in rows {
        let MetadataGridRow::Data(row) = row else {
            continue;
        };
        if pending.contains_key(&row.row_id)
            || suppressed.contains(&row.row_id)
            || normalized_compare_value(row.id3_value.as_deref()).is_some()
        {
            continue;
        }
        let Some(frame) = row.id3_frame.as_deref() else {
            continue;
        };
        if !id3v24_drag_copy_frame_is_writable(frame) {
            continue;
        }
        if !frame_writable_in_format(frame) {
            continue;
        }
        let dest = target_for(frame);
        if non_mp3 && populated_destinations.contains(&dest) {
            continue;
        }
        let Some((source, source_value)) = auto_id3_source_value(row) else {
            continue;
        };
        let existing_value = pending
            .values()
            .find(|edit| target_for(&edit.frame) == dest)
            .map(|edit| edit.value.as_str())
            .or(row.id3_value.as_deref());
        let Some(value) =
            format_source_value_for_id3v24(frame, &row.field, existing_value, &source_value)
        else {
            continue;
        };
        // Aliased frames (TYER + TDRC → DATE on Vorbis) would otherwise both
        // stage the same value; keep only the first.
        if non_mp3
            && pending
                .values()
                .any(|edit| target_for(&edit.frame) == dest && edit.frame != frame)
        {
            continue;
        }
        update_matching_pending_target_values(&mut pending, frame, &value);
        pending.insert(
            row.row_id.clone(),
            PendingId3Edit {
                field: row.field.clone(),
                frame: frame.to_string(),
                value,
                source,
            },
        );
    }
    pending
}

pub fn auto_id3_source_value(row: &AlignedCompareRow) -> Option<(MetadataColumn, String)> {
    let rss = normalized_compare_value(row.rss_value.as_deref());
    let musicbrainz = normalized_compare_value(row.musicbrainz_value.as_deref());
    match (rss, musicbrainz) {
        (Some(rss), Some(musicbrainz)) if rss == musicbrainz => Some((MetadataColumn::Rss, rss)),
        (Some(_), Some(_)) => None,
        (Some(rss), None) => Some((MetadataColumn::Rss, rss)),
        (None, Some(musicbrainz)) => Some((MetadataColumn::MusicBrainz, musicbrainz)),
        (None, None) => None,
    }
}

pub fn update_matching_pending_target_values(
    pending: &mut BTreeMap<String, PendingId3Edit>,
    frame: &str,
    value: &str,
) {
    if matches!(
        id3_frame_base(frame),
        "WCOM" | "WOAR" | "COMM" | "TMCL" | "TIPL"
    ) {
        return;
    }
    let target = pending_id3_target_key(frame);
    for edit in pending.values_mut() {
        if pending_id3_target_key(&edit.frame) == target {
            edit.value = value.to_string();
        }
    }
}

pub fn id3_frame_group_key(frame_id: &str) -> &'static str {
    match id3_frame_base(frame_id) {
        "TALB" | "TIT1" | "TIT2" | "TIT3" | "TOAL" | "TPOS" | "TRCK" | "TSRC" | "TSST" => {
            "identification-release-structure"
        }
        "TCOM" | "TENC" | "TEXT" | "TIPL" | "TMCL" | "TOLY" | "TOPE" | "TPE1" | "TPE2" | "TPE3"
        | "TPE4" => "people-credits",
        "TBPM" | "TCON" | "TCOP" | "TDEN" | "TDLY" | "TDOR" | "TDRC" | "TDRL" | "TDTG" | "TFLT"
        | "TKEY" | "TLAN" | "TLEN" | "TMED" | "TMOO" | "TOFN" | "TOWN" | "TPRO" | "TPUB"
        | "TRSN" | "TRSO" | "TSOA" | "TSOP" | "TSOT" | "TSSE" | "TXXX" => {
            "descriptive-technical-rights-text"
        }
        "TDAT" | "TIME" | "TORY" | "TRDA" | "TYER" => "descriptive-technical-rights-text",
        "WCOM" | "WCOP" | "WOAF" | "WOAR" | "WOAS" | "WORS" | "WPAY" | "WPUB" | "WXXX" => {
            "url-link-frames"
        }
        "APIC" | "COMM" | "GEOB" | "PCNT" | "POPM" | "SYLT" | "USER" | "USLT" => {
            "lyrics-comments-artwork-user-facing-content"
        }
        "AENC" | "ENCR" | "GRID" | "LINK" | "PRIV" | "SIGN" | "UFID" => {
            "identity-linking-private-registration"
        }
        "ASPI" | "ETCO" | "EQU2" | "MLLT" | "POSS" | "RBUF" | "RVA2" | "RVRB" | "SEEK" | "SYTC" => {
            "timing-seeking-audio-analysis-playback-control"
        }
        "COMR" | "MCDI" | "OWNE" => "music-disc-acquisition-commerce",
        _ => "unknown",
    }
}

pub fn track_metadata_rows(
    track_context: &TrackContext,
    musicbrainz: Option<&MusicBrainzCandidate>,
    show_musicbrainz: bool,
) -> Vec<MetadataGridRow> {
    let track = &track_context.track;
    let mut rows = BTreeMap::<&'static str, Vec<MetadataGridRow>>::new();
    push_track_metadata_row(
        &mut rows,
        "identification-release-structure",
        "Title",
        source_value_for_metadata_field("Title", track_context),
        musicbrainz_value_for_field("Title", musicbrainz),
    );
    push_track_metadata_row(
        &mut rows,
        "people-credits",
        "Artist",
        source_value_for_metadata_field("Artist", track_context),
        musicbrainz_value_for_field("Artist", musicbrainz),
    );
    push_track_metadata_row(
        &mut rows,
        "people-credits",
        "Album artist",
        source_value_for_metadata_field("Album artist", track_context),
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "identification-release-structure",
        "Album/Feed",
        source_value_for_metadata_field("Album/Feed", track_context),
        musicbrainz_value_for_field("Album/Feed", musicbrainz),
    );
    let track_num = track.track_number.map(|n| n.to_string());
    let total_tracks = musicindex_total_tracks(track_context);
    let mb_track = musicbrainz_value_for_field("Track #", musicbrainz);
    let mb_total = musicbrainz_value_for_field("Total tracks", musicbrainz);
    push_track_metadata_row(
        &mut rows,
        "identification-release-structure",
        "Track #",
        format_track_slash_total(track_num.as_deref(), total_tracks.as_deref()),
        format_track_slash_total(mb_track.as_deref(), mb_total.as_deref()),
    );
    push_track_metadata_row(
        &mut rows,
        "descriptive-technical-rights-text",
        "Publisher",
        source_value_for_metadata_field("Publisher", track_context),
        musicbrainz_value_for_field("Publisher", musicbrainz),
    );
    push_track_metadata_row(
        &mut rows,
        "identity-linking-private-registration",
        "RSS track guid",
        track.track_guid.clone(),
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "identity-linking-private-registration",
        "RSS feed guid",
        track.feed_guid.clone().or_else(|| {
            track_context
                .feed
                .as_ref()
                .and_then(|feed| feed.feed_guid.clone())
        }),
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "identity-linking-private-registration",
        "Nostr handle",
        track_nostr(track),
        None,
    );
    if let Some(feed) = track_context.feed.as_ref() {
        let feed_nostr_value = feed_nostr(feed);
        if normalized_compare_value(feed_nostr_value.as_deref())
            != normalized_compare_value(track_nostr(track).as_deref())
        {
            push_track_metadata_row(
                &mut rows,
                "identity-linking-private-registration",
                "RSS feed nostr handle",
                feed_nostr_value,
                None,
            );
        }
    }
    push_track_metadata_row(
        &mut rows,
        "url-link-frames",
        "Website",
        track_website(track),
        // ADR 0080 Decision 8: the item page (`WOAF`) gets no MusicBrainz
        // value.
        musicbrainz_value_for_field("Website", musicbrainz),
    );
    push_track_metadata_row(
        &mut rows,
        "url-link-frames",
        "Funding",
        track_funding(track),
        None,
    );
    // ADR 0080 Decision 3: the RSS "Label" row holds the confirmed labels.
    // The MusicBrainz label shares the row.
    push_track_metadata_row(
        &mut rows,
        "people-credits",
        "Label",
        source_value_for_metadata_field("Label", track_context),
        musicbrainz_value_for_field("Label", musicbrainz),
    );
    // ADR 0080 Decision 13: one language code, item before channel.
    push_track_metadata_row(
        &mut rows,
        "descriptive-technical-rights-text",
        "Language",
        source_value_for_metadata_field("Language", track_context),
        None,
    );
    // ADR 0080 Decision 11: the RSS license has its own rows. The
    // MusicBrainz "License" row is a separate row that the MusicBrainz
    // remainder rows add.
    let (license_url, license_name) = resolved_license(track, track_context.feed.as_ref());
    push_track_metadata_row(
        &mut rows,
        "url-link-frames",
        "License URL",
        license_url,
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "url-link-frames",
        "License name",
        license_name,
        None,
    );
    if let Some(feed) = track_context.feed.as_ref() {
        // ADR 0080 Decision 2: the item page writes to `WOAF` and the
        // channel website writes to `WOAR`. The row shows even when the two
        // values are equal, because each now writes its own frame.
        push_track_metadata_row(
            &mut rows,
            "url-link-frames",
            "RSS feed website",
            feed_website(feed),
            musicbrainz_value_for_field("RSS feed website", musicbrainz),
        );
        // ADR 0080 Decision 10: the channel funding link. A file holds one
        // `WPAY` value, and the writer resolves item over channel.
        push_track_metadata_row(
            &mut rows,
            "url-link-frames",
            "RSS feed funding",
            feed_funding(feed),
            None,
        );
    }
    push_track_metadata_row(
        &mut rows,
        "descriptive-technical-rights-text",
        "Release date",
        musicindex_release_date(track_context),
        musicbrainz_value_for_field("Release date", musicbrainz),
    );
    push_track_metadata_row(
        &mut rows,
        "descriptive-technical-rights-text",
        "Release year",
        musicindex_release_date(track_context),
        musicbrainz_value_for_field("Release date", musicbrainz),
    );
    push_track_metadata_row(
        &mut rows,
        "descriptive-technical-rights-text",
        "Duration",
        track.duration_secs.map(fmt_dur),
        musicbrainz_value_for_field("Duration", musicbrainz),
    );
    if let Some(explicit) = track.explicit.and_then(explicit_metadata_value) {
        push_track_metadata_row(
            &mut rows,
            "descriptive-technical-rights-text",
            "Explicit",
            Some(explicit),
            None,
        );
    }
    push_track_metadata_row(
        &mut rows,
        "lyrics-comments-artwork-user-facing-content",
        "Artwork",
        track_artwork_url(track_context),
        None,
    );
    // ADR 0080 Decision 9: the broadcast producers read the artwork URL
    // from this text frame. A write filters the value by
    // `valid_musicindex_image_url`, so an invalid or oversized value gives
    // no edit, apart from the "Artwork" row above.
    push_track_metadata_row(
        &mut rows,
        "lyrics-comments-artwork-user-facing-content",
        "Podcast Image",
        track_artwork_url(track_context),
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "lyrics-comments-artwork-user-facing-content",
        "Transcript",
        track_transcript_url(track),
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "lyrics-comments-artwork-user-facing-content",
        "Transcript text",
        track_transcript_url(track),
        None,
    );
    push_track_metadata_row(
        &mut rows,
        "people-credits",
        "Contributors",
        track
            .source_contributors
            .as_deref()
            .and_then(musicindex_contributors_id3_value),
        musicbrainz_value_for_field("Contributors", musicbrainz),
    );
    if let Some(contributors) = track.source_contributors.as_deref() {
        for (field, frame, value) in contributor_id3_rows(contributors) {
            push_grouped_metadata_data_row(
                &mut rows,
                "people-credits",
                AlignedCompareRow {
                    row_id: compare_row_id(&field),
                    field,
                    rss_value: Some(value),
                    id3_value: None,
                    id3_frame: Some(frame.into()),
                    musicbrainz_value: None,
                    musicbrainz_key: None,
                    id3_status: ComparisonStatus::MissingTag,
                    musicbrainz_status: ComparisonStatus::MissingBoth,
                },
            );
        }
    }
    push_track_metadata_row(
        &mut rows,
        "music-disc-acquisition-commerce",
        "Value Routes",
        track
            .payment_routes
            .as_deref()
            .and_then(summarize_value_routes),
        None,
    );
    // ADR 0075 packet 049: "Release date" above always shows the track's own
    // date, never a feed date. A separate "RSS item pubdate" row would
    // always repeat that same value, so this page no longer shows one.
    let item_description = source_value_for_metadata_field("Description", track_context);
    push_track_metadata_row(
        &mut rows,
        "descriptive-technical-rights-text",
        "Description",
        item_description.clone(),
        None,
    );
    if item_description.is_none() {
        // ADR 0080 Decision 5: the channel description gets its own row and
        // frame only when the item states none.
        push_track_metadata_row(
            &mut rows,
            "descriptive-technical-rights-text",
            "Album description",
            source_value_for_metadata_field("Album description", track_context),
            None,
        );
    }

    if show_musicbrainz {
        if let Some(candidate) = musicbrainz {
            for row in musicbrainz_remainder_rows(candidate, track_context, None) {
                push_grouped_metadata_data_row(
                    &mut rows,
                    metadata_field_group_key(&row.field),
                    row,
                );
            }
        }
    }

    grouped_metadata_rows(rows)
}

pub fn musicindex_total_tracks(track_context: &TrackContext) -> Option<String> {
    let feed = track_context.feed.as_ref()?;
    feed.episode_count
        .map(|count| count.to_string())
        .or_else(|| feed.tracks.as_ref().map(|tracks| tracks.len().to_string()))
}

pub fn push_track_metadata_row(
    rows: &mut BTreeMap<&'static str, Vec<MetadataGridRow>>,
    group_key: &'static str,
    field: &str,
    rss_value: Option<String>,
    musicbrainz_value: Option<String>,
) {
    let rss_value = drop_placeholder_source_text(rss_value);
    let musicbrainz_status =
        compare_optional_values(rss_value.as_deref(), musicbrainz_value.as_deref());
    push_grouped_metadata_data_row(
        rows,
        group_key,
        AlignedCompareRow {
            row_id: compare_row_id(field),
            field: field.into(),
            rss_value,
            id3_value: None,
            id3_frame: id3_frame_hint(field).map(str::to_string),
            musicbrainz_value,
            musicbrainz_key: musicbrainz_key_for_field(field).map(str::to_string),
            id3_status: ComparisonStatus::MissingTag,
            musicbrainz_status,
        },
    );
}

pub fn aligned_compare_rows(
    result: &TagCompareResult,
    track_context: &TrackContext,
    musicbrainz: Option<&MusicBrainzCandidate>,
    show_musicbrainz: bool,
    expanded_id3_frame_groups: &BTreeSet<String>,
) -> Vec<MetadataGridRow> {
    let mut grouped_rows = BTreeMap::<&'static str, Vec<MetadataGridRow>>::new();
    for row in &result.rows {
        let musicbrainz_value = musicbrainz_value_for_field(row.field, musicbrainz);
        let (rss_value, id3_value, mb_value, id3_compare_value) = if row.field == "Track #" {
            let total_rss = musicindex_total_tracks(track_context);
            let total_mb = musicbrainz_value_for_field("Total tracks", musicbrainz);
            let source_track = drop_placeholder_source_text(row.source_value.clone())
                .or_else(|| source_value_for_metadata_field(row.field, track_context));
            let id3_track_display =
                id3_value_for_field(row.field, result).or_else(|| row.tag_value.clone());
            let id3_track_compare = row
                .tag_value
                .clone()
                .or_else(|| id3_compare_value_for_field(row.field, result));
            (
                format_track_slash_total(source_track.as_deref(), total_rss.as_deref()),
                format_track_slash_total(
                    id3_track_display.as_deref(),
                    result.total_tracks.as_deref(),
                ),
                format_track_slash_total(musicbrainz_value.as_deref(), total_mb.as_deref()),
                format_track_slash_total(
                    id3_track_compare.as_deref(),
                    result.total_tracks.as_deref(),
                ),
            )
        } else {
            let id3_value =
                id3_value_for_field(row.field, result).or_else(|| row.tag_value.clone());
            let id3_compare_value = row
                .tag_value
                .clone()
                .or_else(|| id3_compare_value_for_field(row.field, result));
            (
                drop_placeholder_source_text(row.source_value.clone())
                    .or_else(|| source_value_for_metadata_field(row.field, track_context)),
                id3_value,
                musicbrainz_value,
                id3_compare_value,
            )
        };
        let id3_compare_value = if row.field == "License URL" {
            license_url_compare_value(rss_value.as_deref(), id3_compare_value, result)
        } else {
            id3_compare_value
        };
        let id3_status = compare_id3_field_values(
            row.field,
            rss_value.as_deref(),
            id3_compare_value.as_deref(),
        );
        let musicbrainz_status = compare_optional_values(rss_value.as_deref(), mb_value.as_deref());
        push_grouped_metadata_data_row(
            &mut grouped_rows,
            metadata_field_group_key(row.field),
            AlignedCompareRow {
                row_id: compare_row_id(row.field),
                field: row.field.to_string(),
                rss_value,
                id3_value,
                id3_frame: id3_frame_hint(row.field).map(str::to_string),
                musicbrainz_status,
                musicbrainz_value: mb_value,
                musicbrainz_key: musicbrainz_key_for_field(row.field).map(str::to_string),
                id3_status,
            },
        );
    }

    let release_year_rss = musicindex_release_date(track_context)
        .or_else(|| comparison_source_value(result, "Release date"))
        .and_then(|value| release_year_from_value(&value));
    // ADR 0080 Decision 3 and task 017 use the writer's file date when TYER is absent.
    let release_year_id3 = id3_value_for_field("Release year", result).or_else(|| {
        id3_value_for_field("Release date", result)
            .and_then(|value| release_year_from_value(&value))
    });
    let release_year_musicbrainz = musicbrainz_value_for_field("Release date", musicbrainz)
        .and_then(|value| release_year_from_value(&value));
    let release_year_status =
        compare_optional_values(release_year_rss.as_deref(), release_year_id3.as_deref());
    let release_year_musicbrainz_status = compare_optional_values(
        release_year_rss.as_deref(),
        release_year_musicbrainz.as_deref(),
    );
    push_grouped_metadata_data_row(
        &mut grouped_rows,
        "descriptive-technical-rights-text",
        AlignedCompareRow {
            row_id: compare_row_id("Release year"),
            field: "Release year".into(),
            rss_value: release_year_rss,
            id3_value: release_year_id3,
            id3_frame: id3_frame_hint("Release year").map(str::to_string),
            musicbrainz_value: release_year_musicbrainz,
            musicbrainz_key: musicbrainz_key_for_field("Release date").map(str::to_string),
            id3_status: release_year_status,
            musicbrainz_status: release_year_musicbrainz_status,
        },
    );
    if let Some(tempo_id3) = id3_value_for_field("Tempo", result) {
        push_grouped_metadata_data_row(
            &mut grouped_rows,
            "timing-seeking-audio-analysis-playback-control",
            AlignedCompareRow {
                row_id: compare_row_id("Tempo"),
                field: "Tempo".into(),
                rss_value: None,
                id3_value: Some(tempo_id3),
                id3_frame: id3_frame_hint("Tempo").map(str::to_string),
                musicbrainz_value: None,
                musicbrainz_key: None,
                id3_status: ComparisonStatus::MissingSource,
                musicbrainz_status: ComparisonStatus::MissingBoth,
            },
        );
    }

    let contributors_rss = musicindex_contributors_id3_value(&result.contributors);
    let contributors_id3 = id3_value_for_field("Contributors", result);
    let contributors_id3_compare = id3_compare_value_for_field("Contributors", result);
    let contributors_musicbrainz = musicbrainz_value_for_field("Contributors", musicbrainz);
    let contributors_status = compare_id3_field_values(
        "Contributors",
        contributors_rss.as_deref(),
        contributors_id3_compare.as_deref(),
    );
    let contributors_musicbrainz_status = compare_optional_values(
        contributors_rss.as_deref(),
        contributors_musicbrainz.as_deref(),
    );
    push_grouped_metadata_data_row(
        &mut grouped_rows,
        "people-credits",
        AlignedCompareRow {
            row_id: compare_row_id("Contributors"),
            field: "Contributors".into(),
            rss_value: contributors_rss,
            id3_value: contributors_id3,
            id3_frame: id3_frame_hint("Contributors").map(str::to_string),
            musicbrainz_value: contributors_musicbrainz,
            musicbrainz_key: Some("track.artist-credit.name".into()),
            id3_status: contributors_status,
            musicbrainz_status: contributors_musicbrainz_status,
        },
    );
    for (field, frame, value) in contributor_id3_rows(&result.contributors) {
        let id3_value = id3_value_for_field(&field, result)
            .or_else(|| id3_values_for_frame(result, id3_frame_base(frame), &[]));
        let id3_status =
            compare_id3_field_values(&field, Some(value.as_str()), id3_value.as_deref());
        push_grouped_metadata_data_row(
            &mut grouped_rows,
            "people-credits",
            AlignedCompareRow {
                row_id: compare_row_id(&field),
                field,
                rss_value: Some(value),
                id3_value,
                id3_frame: Some(frame.into()),
                musicbrainz_value: None,
                musicbrainz_key: None,
                id3_status,
                musicbrainz_status: ComparisonStatus::MissingBoth,
            },
        );
    }
    let value_routes_rss = summarize_value_routes(&result.value_routes);
    let value_routes_id3 = id3_value_for_field("Value Routes", result);
    let value_routes_status =
        compare_optional_values(value_routes_rss.as_deref(), value_routes_id3.as_deref());
    push_grouped_metadata_data_row(
        &mut grouped_rows,
        "music-disc-acquisition-commerce",
        AlignedCompareRow {
            row_id: compare_row_id("Value Routes"),
            field: "Value Routes".into(),
            rss_value: value_routes_rss,
            id3_value: value_routes_id3,
            id3_frame: id3_frame_hint("Value Routes").map(str::to_string),
            musicbrainz_value: None,
            musicbrainz_key: None,
            id3_status: value_routes_status,
            musicbrainz_status: ComparisonStatus::MissingTag,
        },
    );
    let description_rss = source_value_for_metadata_field("Description", track_context);
    let description_id3 = id3_value_for_field("Description", result);
    let description_status =
        compare_optional_values(description_rss.as_deref(), description_id3.as_deref());
    let item_has_description = description_rss.is_some();
    push_grouped_metadata_data_row(
        &mut grouped_rows,
        "descriptive-technical-rights-text",
        AlignedCompareRow {
            row_id: compare_row_id("Description"),
            field: "Description".into(),
            rss_value: description_rss,
            id3_value: description_id3,
            id3_frame: id3_frame_hint("Description").map(str::to_string),
            musicbrainz_value: None,
            musicbrainz_key: None,
            id3_status: description_status,
            musicbrainz_status: ComparisonStatus::MissingBoth,
        },
    );
    if !item_has_description {
        // ADR 0080 Decision 5: the album description row shows the channel
        // description, with its own frame, only when the item has none.
        let album_description_rss =
            source_value_for_metadata_field("Album description", track_context);
        let album_description_id3 = id3_value_for_field("Album description", result);
        let album_description_status = compare_optional_values(
            album_description_rss.as_deref(),
            album_description_id3.as_deref(),
        );
        push_grouped_metadata_data_row(
            &mut grouped_rows,
            "descriptive-technical-rights-text",
            AlignedCompareRow {
                row_id: compare_row_id("Album description"),
                field: "Album description".into(),
                rss_value: album_description_rss,
                id3_value: album_description_id3,
                id3_frame: id3_frame_hint("Album description").map(str::to_string),
                musicbrainz_value: None,
                musicbrainz_key: None,
                id3_status: album_description_status,
                musicbrainz_status: ComparisonStatus::MissingBoth,
            },
        );
    }
    let transcript_rss = track_transcript_url(&track_context.track);
    for field in ["Transcript", "Transcript text"] {
        let transcript_id3 = id3_value_for_field(field, result);
        let transcript_status =
            compare_id3_field_values(field, transcript_rss.as_deref(), transcript_id3.as_deref());
        push_grouped_metadata_data_row(
            &mut grouped_rows,
            "lyrics-comments-artwork-user-facing-content",
            AlignedCompareRow {
                row_id: compare_row_id(field),
                field: field.into(),
                rss_value: transcript_rss.clone(),
                id3_value: transcript_id3,
                id3_frame: id3_frame_hint(field).map(str::to_string),
                musicbrainz_value: None,
                musicbrainz_key: None,
                id3_status: transcript_status,
                musicbrainz_status: ComparisonStatus::MissingBoth,
            },
        );
    }

    if show_musicbrainz {
        if let Some(candidate) = musicbrainz {
            for row in musicbrainz_remainder_rows(candidate, track_context, Some(result)) {
                push_grouped_metadata_data_row(
                    &mut grouped_rows,
                    metadata_field_group_key(&row.field),
                    row,
                );
            }
        }
    }

    let mut rows = Vec::new();
    let aligned_frame_ids = aligned_id3_frame_ids(&grouped_rows);
    for &(group_key, label) in ID3V24_FRAME_GROUPS {
        let group_rows = grouped_rows.remove(group_key).unwrap_or_default();
        let unused = unused_id3v24_frames_for_group(result, group_key);
        let used = used_id3_fields_for_group(result, group_key, &aligned_frame_ids);
        let expanded = expanded_id3_frame_groups.contains(group_key);
        rows.push(metadata_group_row(
            label,
            Some(group_key),
            expanded,
            unused.len(),
        ));
        rows.extend(
            group_rows
                .into_iter()
                .filter(|row| expanded || !metadata_row_collapsed_by_default(row)),
        );
        rows.extend(
            used.into_iter()
                .filter(|field| expanded || !id3_field_collapsed_by_default(field))
                .map(used_id3_field_row),
        );
        rows.extend(unused.into_iter().map(id3_unused_frame_row));
    }

    rows.extend(grouped_metadata_rows(grouped_rows));

    rows
}

pub fn aligned_id3_frame_ids(
    grouped_rows: &BTreeMap<&'static str, Vec<MetadataGridRow>>,
) -> BTreeSet<String> {
    let mut frame_ids = BTreeSet::new();
    for row in grouped_rows.values().flat_map(|rows| rows.iter()) {
        let MetadataGridRow::Data(row) = row else {
            continue;
        };
        if let Some(frame) = row.id3_frame.as_deref() {
            frame_ids.insert(pending_id3_target_key(frame));
        }
        for frame in grouped_id3_frame_keys(&row.field) {
            frame_ids.insert(frame);
        }
    }
    frame_ids
}

pub fn push_grouped_metadata_data_row(
    rows: &mut BTreeMap<&'static str, Vec<MetadataGridRow>>,
    group_key: &'static str,
    row: AlignedCompareRow,
) {
    rows.entry(group_key)
        .or_default()
        .push(metadata_data_row(row));
}

pub fn grouped_metadata_rows(
    mut grouped_rows: BTreeMap<&'static str, Vec<MetadataGridRow>>,
) -> Vec<MetadataGridRow> {
    let mut rows = Vec::new();
    for &(group_key, label) in ID3V24_FRAME_GROUPS {
        if let Some(group_rows) = grouped_rows.remove(group_key) {
            if !group_rows.is_empty() {
                rows.push(metadata_group_row(label, None, false, 0));
                rows.extend(group_rows);
            }
        }
    }

    for (_group_key, group_rows) in grouped_rows {
        if !group_rows.is_empty() {
            rows.push(metadata_group_row("Other metadata", None, false, 0));
            rows.extend(group_rows);
        }
    }

    rows
}

pub fn metadata_field_group_key(field: &str) -> &'static str {
    if performer_instrument_field(field).is_some() {
        return "people-credits";
    }
    match field {
        "Title"
        | "Album/Feed"
        | "Track #"
        | "MusicBrainz recording"
        | "MusicBrainz release"
        | "MusicBrainz release group"
        | "Media"
        | "Disc #"
        | "Disc subtitle"
        | "Total tracks"
        | "ISRC" => "identification-release-structure",
        "Artist" | "Contributors" | "Label" => "people-credits",
        "Publisher"
        | "Language"
        | "Release date"
        | "Release year"
        | "RSS item pubdate"
        | "Release country"
        | "Release status"
        | "Release packaging"
        | "Barcode"
        | "Release note"
        | "Release type"
        | "Release secondary types"
        | "Track note"
        | "Duration"
        | "Explicit"
        | "Description" => "descriptive-technical-rights-text",
        "Tempo" => "timing-seeking-audio-analysis-playback-control",
        "Artwork" | "Podcast Image" | "Transcript" | "Transcript text" => {
            "lyrics-comments-artwork-user-facing-content"
        }
        "Website" | "RSS feed website" | "Funding" | "RSS feed funding" | "License"
        | "License URL" | "License name" => "url-link-frames",
        "Nostr handle" | "RSS feed nostr handle" => "identity-linking-private-registration",
        "Value Routes" => "music-disc-acquisition-commerce",
        "Composer" | "Lyricist" | "Lead performer" | "Album artist" | "Conductor" | "Remixer"
        | "Original artist" | "Original lyricist" | "Involved musicians" => "people-credits",
        _ => "unknown",
    }
}

pub fn metadata_row_collapsed_by_default(row: &MetadataGridRow) -> bool {
    match row {
        MetadataGridRow::Group(_) => false,
        MetadataGridRow::Data(row) => {
            // Artwork, Transcript, Transcript text are always visible even when
            // the content group is collapsed — they become clickable to reveal
            // their content inline.
            if matches!(
                row.field.as_str(),
                "Artwork" | "Transcript" | "Transcript text"
            ) {
                return false;
            }
            row.id3_frame
                .as_deref()
                .is_some_and(id3_frame_collapsed_by_default)
        }
    }
}

/// Returns true for fields whose values should be shown inline on click
/// rather than always expanded.
pub fn metadata_field_is_expandable(field: &str) -> bool {
    matches!(
        field,
        "Contributors" | "Value Routes" | "Artwork" | "Transcript" | "Transcript text"
    )
}

pub fn id3_field_collapsed_by_default(field: &Id3Field) -> bool {
    id3_frame_collapsed_by_default(&field.frame_id)
}

fn id3_frame_collapsed_by_default(frame_label: &str) -> bool {
    matches!(id3_frame_base(frame_label), "SYLT" | "USLT")
}

pub fn musicbrainz_value_for_field(
    field: &str,
    candidate: Option<&MusicBrainzCandidate>,
) -> Option<String> {
    let candidate = candidate?;
    match field {
        "Title" => Some(candidate.title.clone()),
        "Artist" => candidate.artist.clone(),
        "Album/Feed" => candidate.release_title.clone(),
        "Track #" => candidate.track_number.clone(),
        "Total tracks" => candidate.total_tracks.map(|count| count.to_string()),
        "Publisher" => None,
        // ADR 0080 Decision 3: the MusicBrainz label shares the "Label" row
        // and stays apart from the RSS value.
        "Label" => join_values(&candidate.labels),
        "Contributors" => candidate
            .track_artist
            .clone()
            .or_else(|| candidate.artist.clone()),
        // ADR 0080 Decision 8: only the release group's official homepage
        // relation goes to the channel website row. The item page row
        // ("Website") gets no MusicBrainz value.
        "RSS feed website" => musicbrainz_official_homepage_url(candidate),
        "Release date" => candidate.release_date.clone(),
        "Duration" => candidate.track_length_ms.map(fmt_ms),
        _ => None,
    }
}

pub fn musicbrainz_key_for_field(field: &str) -> Option<&'static str> {
    match field {
        "Title" => Some("recording.title"),
        "Artist" => Some("artist-credit.name"),
        "Album/Feed" => Some("release.title"),
        "Track #" => Some("track.number/medium.track-count"),
        "Label" => Some("label-info"),
        "Contributors" => Some("track.artist-credit.name"),
        "RSS feed website" => Some("release-group.relations.official homepage"),
        "Release date" => Some("release.date"),
        "Duration" => Some("track.length"),
        _ => None,
    }
}

/// The release group's official homepage relation (ADR 0080 Decision 8). A
/// homepage relation stated by the release itself, rather than its release
/// group, is not this row's value; `musicbrainz_relation_type_rows` shows it
/// as a read-only row instead.
fn musicbrainz_official_homepage_url(candidate: &MusicBrainzCandidate) -> Option<String> {
    candidate
        .url_relations
        .iter()
        .find(|relation| is_release_group_official_homepage(relation))
        .map(|relation| relation.url.clone())
}

fn is_release_group_official_homepage(relation: &MusicBrainzUrlRelation) -> bool {
    relation.relation_type == "official homepage"
        && relation.owner == MusicBrainzRelationOwner::ReleaseGroup
}

/// The release's own license relations (ADR 0080 Decision 8). A license
/// relation stated by the release group, rather than the release, is not
/// consumed here; `musicbrainz_relation_type_rows` shows it as a read-only
/// row instead.
fn is_release_license(relation: &MusicBrainzUrlRelation) -> bool {
    relation.relation_type == "license" && relation.owner == MusicBrainzRelationOwner::Release
}

pub fn musicbrainz_remainder_rows(
    candidate: &MusicBrainzCandidate,
    track_context: &TrackContext,
    result: Option<&TagCompareResult>,
) -> Vec<AlignedCompareRow> {
    let mut rows = Vec::new();
    let mut push = |field: &str, musicbrainz_key: &str, value: Option<String>| {
        push_musicbrainz_only_row(
            &mut rows,
            track_context,
            result,
            field,
            musicbrainz_key,
            value,
        );
    };

    push(
        "MusicBrainz recording",
        "recording.id",
        Some(candidate.recording_id.clone()),
    );
    push(
        "MusicBrainz release",
        "release.id",
        candidate.release_id.clone(),
    );
    push(
        "MusicBrainz release group",
        "release-group.id",
        candidate.release_group_id.clone(),
    );
    push(
        "Release country",
        "release.country",
        candidate.country.clone(),
    );
    push(
        "Release status",
        "release.status",
        candidate.release_status.clone(),
    );
    push(
        "Release packaging",
        "release.packaging",
        candidate.release_packaging.clone(),
    );
    push(
        "Barcode",
        "release.barcode",
        candidate.release_barcode.clone(),
    );
    push(
        "Release note",
        "release.disambiguation",
        candidate.release_disambiguation.clone(),
    );
    push(
        "Release type",
        "release-group.primary-type",
        candidate.release_group_type.clone(),
    );
    push(
        "Release secondary types",
        "release-group.secondary-types",
        join_values(&candidate.release_group_secondary_types),
    );
    // ADR 0080 Decision 3: the RSS "Label" row carries the MusicBrainz label.
    // This row stands alone only for a compare that has no "Label" row. The
    // metadata page (`result` is `None`) always has the RSS row.
    if result.is_some_and(|result| result.rows.iter().all(|row| row.field != "Label")) {
        push("Label", "label-info", join_values(&candidate.labels));
    }
    push("Media", "medium.format", candidate.format.clone());
    push(
        "Disc #",
        "medium.position",
        candidate
            .medium_position
            .map(|position| position.to_string()),
    );
    push(
        "Disc subtitle",
        "medium.title",
        candidate.medium_title.clone(),
    );
    push(
        "Track note",
        "recording.disambiguation",
        candidate.track_disambiguation.clone(),
    );
    push("ISRC", "recording.isrcs", join_values(&candidate.isrcs));

    if let Some(row) = musicbrainz_license_row(candidate, track_context, result) {
        rows.push(row);
    }
    rows.extend(musicbrainz_relation_type_rows(candidate));

    rows
}

/// The "License" row (ADR 0080 Decision 8). One license relation of the
/// release writes `WCOP`. More than one writes `TXXX:LICENSE`, joined the
/// same way `join_values` joins every other multi-value field, so the
/// values stay idempotent through the same string on a repeated write.
/// `None` when the release states no license.
fn musicbrainz_license_row(
    candidate: &MusicBrainzCandidate,
    track_context: &TrackContext,
    result: Option<&TagCompareResult>,
) -> Option<AlignedCompareRow> {
    let license_urls = candidate
        .url_relations
        .iter()
        .filter(|relation| is_release_license(relation))
        .map(|relation| relation.url.clone())
        .collect::<Vec<_>>();
    let (frame, value): (&str, String) = match license_urls.as_slice() {
        [] => return None,
        [one] => (LICENSE_URL_FRAME, one.clone()),
        many => (LICENSE_LIST_FRAME, join_values(many)?),
    };
    let rss_value = musicbrainz_source_value_for_field("License", track_context, result);
    // The exact label keeps `TXXX:Podcast License`, the frame of the RSS
    // license name, out of this read (ADR 0080 Decision 11).
    let id3_value = result.and_then(|result| {
        if frame == LICENSE_LIST_FRAME {
            id3_exact_frame_value(result, LICENSE_LIST_FRAME)
        } else {
            id3_values_for_frame(result, LICENSE_URL_FRAME, &[])
        }
    });
    let id3_status = compare_optional_values(rss_value.as_deref(), id3_value.as_deref());
    let musicbrainz_status = compare_optional_values(rss_value.as_deref(), Some(value.as_str()));
    Some(AlignedCompareRow {
        row_id: compare_row_id("License"),
        field: "License".into(),
        rss_value,
        id3_value,
        id3_frame: Some(frame.into()),
        musicbrainz_value: Some(value),
        musicbrainz_key: Some("release.relations.license".into()),
        id3_status,
        musicbrainz_status,
    })
}

/// A read-only row for each MusicBrainz URL relation that Decision 8 does
/// not resolve to a frame: the row shows the relation type as its label,
/// but it carries no ID3 frame, so the app writes it nowhere. The screen
/// asks the view model, not this row directly, whether a value is writable;
/// a row with no frame is never writable (`auto_populated_pending_id3_edits`
/// already skips a row without one).
fn musicbrainz_relation_type_rows(candidate: &MusicBrainzCandidate) -> Vec<AlignedCompareRow> {
    let mut rows = Vec::new();
    for relation in &candidate.url_relations {
        if is_release_group_official_homepage(relation) || is_release_license(relation) {
            continue;
        }
        let owner_key = match relation.owner {
            MusicBrainzRelationOwner::Release => "release",
            MusicBrainzRelationOwner::ReleaseGroup => "release-group",
        };
        let row_id = unique_musicbrainz_relation_row_id(&rows, &relation.relation_type);
        rows.push(AlignedCompareRow {
            row_id,
            field: relation.relation_type.clone(),
            rss_value: None,
            id3_value: None,
            id3_frame: None,
            musicbrainz_value: Some(relation.url.clone()),
            musicbrainz_key: Some(format!("{owner_key}.relations.{}", relation.relation_type)),
            id3_status: ComparisonStatus::MissingBoth,
            musicbrainz_status: ComparisonStatus::MissingSource,
        });
    }
    rows
}

/// A `compare_row_id` for `relation_type` that does not collide with a row
/// already in `rows`. Two relations of the same type, for example two
/// `"lyrics"` links, would otherwise share one row id.
fn unique_musicbrainz_relation_row_id(rows: &[AlignedCompareRow], relation_type: &str) -> String {
    let base = compare_row_id(relation_type);
    if !rows.iter().any(|row| row.row_id == base) {
        return base;
    }
    let mut suffix = 2;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !rows.iter().any(|row| row.row_id == candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

pub fn push_musicbrainz_only_row(
    rows: &mut Vec<AlignedCompareRow>,
    track_context: &TrackContext,
    result: Option<&TagCompareResult>,
    field: &str,
    musicbrainz_key: &str,
    value: Option<String>,
) {
    if normalized_compare_value(value.as_deref()).is_some() {
        let rss_value = musicbrainz_source_value_for_field(field, track_context, result);
        let id3_value = result.and_then(|result| id3_value_for_field(field, result));
        let id3_status = compare_optional_values(rss_value.as_deref(), id3_value.as_deref());
        let musicbrainz_status = compare_optional_values(rss_value.as_deref(), value.as_deref());
        rows.push(AlignedCompareRow {
            row_id: compare_row_id(field),
            field: field.into(),
            rss_value,
            id3_value,
            id3_frame: id3_frame_hint(field).map(str::to_string),
            musicbrainz_value: value,
            musicbrainz_key: Some(musicbrainz_key.into()),
            id3_status,
            musicbrainz_status,
        });
    }
}

pub fn musicbrainz_source_value_for_field(
    field: &str,
    track_context: &TrackContext,
    result: Option<&TagCompareResult>,
) -> Option<String> {
    let track = &track_context.track;
    result
        .and_then(|result| {
            musicbrainz_equivalent_compare_field(field)
                .and_then(|compare_field| comparison_source_value(result, compare_field))
        })
        .or_else(|| match field {
            "MusicBrainz recording" => source_id_by_scheme(
                track.source_ids.as_deref(),
                &[
                    "musicbrainz_recordingid",
                    "musicbrainz_recording_id",
                    "musicbrainz_trackid",
                    "musicbrainz_track_id",
                ],
            ),
            "MusicBrainz release" => source_id_by_scheme(
                track.source_ids.as_deref(),
                &[
                    "musicbrainz_albumid",
                    "musicbrainz_album_id",
                    "musicbrainz_releaseid",
                    "musicbrainz_release_id",
                ],
            ),
            "MusicBrainz release group" => source_id_by_scheme(
                track.source_ids.as_deref(),
                &[
                    "musicbrainz_releasegroupid",
                    "musicbrainz_release_group_id",
                    "musicbrainz_release_groupid",
                ],
            ),
            "Barcode" => source_id_by_scheme(track.source_ids.as_deref(), &["barcode"]),
            "ISRC" => source_id_by_scheme(track.source_ids.as_deref(), &["isrc"]),
            "Duration" => track.duration_secs.map(fmt_dur),
            "Release year" => musicindex_release_date(track_context),
            _ => source_value_for_metadata_field(field, track_context),
        })
}

fn source_value_for_metadata_field(field: &str, track_context: &TrackContext) -> Option<String> {
    let track = &track_context.track;
    let feed = track_context.feed.as_ref();
    let value = match field {
        "Title" => drop_placeholder_source_text(track.title.clone())
            .as_deref()
            .and_then(format_id3_title),
        "Artist" => drop_placeholder_source_text(track.track_artist.clone()),
        "Album artist" => {
            drop_placeholder_source_text(track.release_artist.clone()).or_else(|| {
                feed.and_then(|feed| drop_placeholder_source_text(feed.release_artist.clone()))
            })
        }
        "Album/Feed" => track
            .feed_title
            .clone()
            .and_then(|value| drop_placeholder_source_text(Some(value)))
            .or_else(|| feed.and_then(|feed| drop_placeholder_source_text(feed.title.clone()))),
        "Track #" => track
            .track_number
            .map(|track_number| track_number.to_string()),
        "Publisher" => drop_placeholder_source_text(track.publisher_text.clone()).or_else(|| {
            feed.and_then(|feed| drop_placeholder_source_text(feed.publisher_text.clone()))
        }),
        // ADR 0080 Decision 3: `TPUB` holds the labels that both sides of a
        // link confirm. The `itunes:owner` name gives only `Publisher`.
        "Label" => join_values(&track_context.confirmed_labels),
        "RSS track guid" => track.track_guid.clone(),
        "RSS feed guid" => track
            .feed_guid
            .clone()
            .or_else(|| feed.and_then(|feed| feed.feed_guid.clone())),
        "Nostr handle" => track_nostr(track),
        "RSS feed nostr handle" => feed.and_then(feed_nostr),
        "Website" => track_website(track),
        "RSS feed website" => feed.and_then(feed_website),
        "Funding" => track_funding(track),
        "RSS feed funding" => feed.and_then(feed_funding),
        "License URL" => resolved_license(track, feed).0,
        "License name" => resolved_license(track, feed).1,
        "Language" => resolved_language(track, feed),
        "Release date" | "Release year" => musicindex_release_date(track_context),
        "Duration" => track.duration_secs.map(fmt_dur),
        "Explicit" => track.explicit.and_then(explicit_metadata_value),
        "Artwork" | "Podcast Image" => track_artwork_url(track_context),
        "Transcript" | "Transcript text" => track_transcript_url(track),
        // ADR 0080 Decision 5: the item description holds only the item's
        // own value. "Album description" carries the channel fallback.
        "Description" => drop_placeholder_source_text(track.description.clone()),
        "Album description" => {
            feed.and_then(|feed| drop_placeholder_source_text(feed.description.clone()))
        }
        "Contributors" => track
            .source_contributors
            .as_deref()
            .and_then(musicindex_contributors_id3_value),
        "Value Routes" => track
            .payment_routes
            .as_deref()
            .and_then(summarize_value_routes),
        _ => None,
    };
    drop_placeholder_source_text(value)
}

pub fn metadata_group_row(
    label: &str,
    key: Option<&str>,
    expanded: bool,
    unused_count: usize,
) -> MetadataGridRow {
    MetadataGridRow::Group(MetadataGroupRow {
        key: key.map(str::to_string),
        label: label.to_string(),
        expanded,
        unused_count,
    })
}

pub fn metadata_data_row(row: AlignedCompareRow) -> MetadataGridRow {
    MetadataGridRow::Data(row)
}

pub fn compare_row_id(field: &str) -> String {
    format!("compare:{}", field.to_ascii_lowercase().replace(' ', "-"))
}

pub fn id3_unused_frame_row(frame_id: &str) -> MetadataGridRow {
    MetadataGridRow::Data(AlignedCompareRow {
        row_id: compare_row_id(&format!("unused-id3-{frame_id}")),
        field: frame_id.to_string(),
        rss_value: None,
        id3_value: None,
        id3_frame: Some(frame_id.to_string()),
        musicbrainz_value: None,
        musicbrainz_key: None,
        id3_status: ComparisonStatus::MissingTag,
        musicbrainz_status: ComparisonStatus::MissingBoth,
    })
}

pub fn used_id3_field_row(field: &Id3Field) -> MetadataGridRow {
    MetadataGridRow::Data(AlignedCompareRow {
        row_id: compare_row_id(&format!("id3-{}", field.frame_id)),
        field: field.frame_id.clone(),
        rss_value: None,
        id3_value: Some(field.value.clone()),
        id3_frame: Some(field.frame_id.clone()),
        musicbrainz_value: None,
        musicbrainz_key: None,
        id3_status: ComparisonStatus::MissingTag,
        musicbrainz_status: ComparisonStatus::MissingBoth,
    })
}

pub fn unused_id3v24_frames_for_group(
    result: &TagCompareResult,
    group_key: &str,
) -> Vec<&'static str> {
    result
        .id3_fields
        .iter()
        .map(|field| id3_frame_base(&field.frame_id))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|frame_id| id3_frame_group_key(frame_id) == group_key)
        .collect::<Vec<_>>()
        .into_iter()
        .flat_map(|used_frame_id| {
            ID3V24_FRAME_IDS
                .iter()
                .find_map(|frame_id| {
                    (id3_frame_base(frame_id) == used_frame_id).then_some(*frame_id)
                })
                .into_iter()
        })
        .filter(|frame_id| {
            !result
                .id3_fields
                .iter()
                .any(|field| id3_frame_base(&field.frame_id) == *frame_id)
        })
        .collect()
}

pub fn used_id3_fields_for_group<'a>(
    result: &'a TagCompareResult,
    group_key: &str,
    aligned_frame_ids: &BTreeSet<String>,
) -> Vec<&'a Id3Field> {
    result
        .id3_fields
        .iter()
        .filter(|field| !id3_frame_is_summarized(&field.frame_id))
        .filter(|field| !aligned_frame_ids.contains(&pending_id3_target_key(&field.frame_id)))
        .filter(|field| id3_frame_group_key(&field.frame_id) == group_key)
        .collect()
}

// ID3 formatting

pub fn id3_value_for_field(field: &str, result: &TagCompareResult) -> Option<String> {
    if let Some(instrument) = performer_instrument_field(field) {
        return id3_involved_people_value(result, "TMCL", &instrument);
    }

    if field == "Tempo" {
        return id3_tempo_values(result);
    }

    if let Some(value) = id3_sort_order_values(field, result) {
        return Some(value);
    }

    if field == "License URL" {
        return join_values(&id3_license_urls(result));
    }

    let frame_label = id3_frame_hint(field)?;
    let frame_id = id3_frame_base(frame_label);
    if frame_id == "TLEN" {
        return id3_values_for_frame(result, frame_id, &[])
            .map(|value| value.parse::<i64>().ok().map(fmt_ms).unwrap_or(value));
    }
    if frame_id == "TXXX" {
        return id3_values_for_frame(result, frame_id, id3_txxx_needles(field));
    }
    if matches!(frame_id, "COMM" | "USLT" | "SYLT") {
        // ADR 0080 Decision 5: "Description" and "Album description" share
        // the same needles ("podcast", "description"), so a loose search
        // would match either frame for both rows. An exact frame label
        // keeps the item row and the channel row apart.
        if matches!(field, "Description" | "Album description") {
            return id3_exact_frame_value(result, frame_label);
        }
        return id3_values_for_frame(result, frame_id, id3_descriptor_needles(field));
    }

    let needles = if field == "MusicBrainz recording" {
        &["musicbrainz"][..]
    } else {
        &[][..]
    };
    id3_values_for_frame(result, frame_id, needles)
}

pub fn id3_compare_value_for_field(field: &str, result: &TagCompareResult) -> Option<String> {
    if let Some(value) = musicbrainz_equivalent_compare_field(field)
        .and_then(|compare_field| comparison_tag_value(result, compare_field))
    {
        return Some(value);
    }

    if let Some(instrument) = performer_instrument_field(field) {
        return id3_involved_people_value(result, "TMCL", &instrument);
    }

    if field == "License URL" {
        return join_values(&id3_license_urls(result));
    }

    let frame_label = id3_frame_hint(field)?;
    let frame_id = id3_frame_base(frame_label);
    if frame_id == "TLEN" {
        return id3_values_for_frame(result, frame_id, &[])
            .map(|value| value.parse::<i64>().ok().map(fmt_ms).unwrap_or(value));
    }
    if frame_id == "TXXX" {
        return id3_values_for_frame(result, frame_id, id3_txxx_needles(field));
    }
    if matches!(frame_id, "COMM" | "USLT" | "SYLT") {
        // ADR 0080 Decision 5: see the matching comment in
        // `id3_value_for_field`.
        if matches!(field, "Description" | "Album description") {
            return id3_exact_frame_value(result, frame_label);
        }
        return id3_values_for_frame(result, frame_id, id3_descriptor_needles(field));
    }

    let needles = if field == "MusicBrainz recording" {
        &["musicbrainz"][..]
    } else {
        &[][..]
    };
    id3_values_for_frame(result, frame_id, needles)
}

pub fn performer_instrument_field(field: &str) -> Option<String> {
    field
        .strip_prefix("Performer [")?
        .strip_suffix(']')
        .map(str::trim)
        .filter(|instrument| !instrument.is_empty())
        .map(ToOwned::to_owned)
}

pub fn id3_involved_people_value(
    result: &TagCompareResult,
    frame_id: &str,
    involvement: &str,
) -> Option<String> {
    let involvement = involvement.to_ascii_lowercase();
    let values = result
        .id3_fields
        .iter()
        .filter(|field| id3_frame_base(&field.frame_id) == frame_id)
        .flat_map(|field| field.value.split(" / "))
        .filter_map(|entry| {
            let (role, name) = involved_people_entry(entry)?;
            role.eq_ignore_ascii_case(&involvement).then_some(name)
        })
        .collect::<Vec<_>>();
    join_values(&values)
}

fn involved_people_entry(entry: &str) -> Option<(String, String)> {
    let entry = entry.trim();
    let (left, right) = entry
        .split_once(": ")
        .or_else(|| entry.split_once(':'))
        .or_else(|| entry.split_once(" - "))?;
    let left = left.trim();
    let right = right.trim();
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let left_is_role = instrument_role(left).is_some() || involved_people_role(left) == left;
    let right_is_role = instrument_role(right).is_some() || involved_people_role(right) == right;
    if left_is_role || !right_is_role {
        Some((left.to_string(), right.to_string()))
    } else {
        Some((right.to_string(), left.to_string()))
    }
}

pub fn format_drag_value_for_id3v24(
    frame_label: &str,
    target_field: &str,
    existing_value: Option<&str>,
    value: &str,
) -> Option<String> {
    let value = sanitize_id3_text(value);
    if value.is_empty() {
        return None;
    }
    // ADR 0080 Decision 9: the artwork URL frame holds a plain `http` or
    // `https` URL of 2,048 characters or fewer, the way `WOAR`/`WOAF` hold
    // a plain URL. This runs before the generic `TXXX` passthrough below,
    // which would otherwise accept any value.
    if frame_label == PODCAST_IMAGE_FRAME {
        return valid_musicindex_image_url(&value);
    }
    let frame_id = id3_frame_base(frame_label);
    match frame_id {
        "TIT2" => format_id3_title(&value),
        "TMCL" => tmcl_value(target_field, &value)?.ok(),
        "TXXX" | "UFID" => Some(value),
        "COMM" | "USLT" | "SYLT" => Some(value),
        "WXXX" => format_id3_web_url(&value),
        // ADR 0080 Decision 8: `WOAR` and `WOAF` hold a plain URL only.
        "WOAR" | "WOAF" => format_id3_website_url(&value),
        "TRCK" => format_slash_number_frame(target_field, existing_value, &value),
        "TPOS" => format_slash_number_frame(target_field, existing_value, &value),
        "TLEN" => format_id3_duration_ms(&value),
        "APIC" => format_id3_url(&value),
        "TYER" => format_id3_timestamp(&value).map(|value| value.chars().take(4).collect()),
        "TDRC" | "TDRL" | "TDOR" => format_id3_timestamp(&value),
        id if id.starts_with('W') => format_id3_web_url(&value),
        _ => Some(value),
    }
}

pub fn format_id3_title(value: &str) -> Option<String> {
    let value = value
        .trim_start()
        .strip_prefix("- ")
        .map(str::trim_start)
        .unwrap_or(value)
        .to_string();
    (!value.trim().is_empty()).then_some(value)
}

/// Musicindex ADR 0101 R-TAG-1 item 4: the crate builds the text of a `TMCL`
/// frame. Each name of a performer row gets one (instrument, name) pair.
/// The function gives `None` for a field that is not a performer row or that
/// has no name, and the crate error for a pair that does not read back the
/// same. HitIt writes no `TMCL` frame for that error (ADR 0080 task 019).
pub fn tmcl_value(
    target_field: &str,
    value: &str,
) -> Option<Result<String, crate::audio_tags::BadInvolvedPerson>> {
    let instrument = performer_instrument_field(target_field)?;
    let names = value
        .split(" / ")
        .filter_map(|name| normalized_compare_value(Some(name)))
        .collect::<Vec<_>>();
    if names.is_empty() {
        return None;
    }
    Some(crate::audio_tags::involved_people_value(
        names
            .iter()
            .map(|name| (instrument.as_str(), name.as_str())),
    ))
}

/// The message for each performer row of the credits that the crate cannot
/// build as a `TMCL` text. The download shows each message to the user.
pub fn tmcl_errors(contributors: &[Contributor]) -> Vec<String> {
    contributor_id3_rows(contributors)
        .into_iter()
        .filter(|(_, frame, _)| *frame == "TMCL")
        .filter_map(|(field, _, value)| tmcl_value(&field, &value)?.err())
        .map(|error| format!("App wrote no TMCL frame: {error}"))
        .collect()
}

pub fn format_source_value_for_id3v24(
    frame_label: &str,
    target_field: &str,
    existing_value: Option<&str>,
    value: &str,
) -> Option<String> {
    // ADR 0080 Decision 8: a URL frame holds a plain URL, with no label text
    // before it. An RSS value and a MusicBrainz value pass through the same
    // URL check.
    format_drag_value_for_id3v24(frame_label, target_field, existing_value, value)
}

pub fn format_slash_number_frame(
    target_field: &str,
    existing_value: Option<&str>,
    value: &str,
) -> Option<String> {
    let (value_position, value_total) = split_slash_number(value);
    let value_position = value_position?;
    let existing = existing_value
        .and_then(|value| normalized_compare_value(Some(value)))
        .unwrap_or_default();
    let (existing_position, existing_total) = split_slash_number(&existing);

    match target_field {
        "Total tracks" => {
            let total = value_total.unwrap_or(value_position);
            existing_position.map(|position| format!("{position}/{total}"))
        }
        "Disc total" => {
            let total = value_total.unwrap_or(value_position);
            existing_position.map(|position| format!("{position}/{total}"))
        }
        _ => {
            if let Some(total) = existing_total.or(value_total) {
                Some(format!("{value_position}/{total}"))
            } else {
                Some(value_position)
            }
        }
    }
}

pub fn split_slash_number(value: &str) -> (Option<String>, Option<String>) {
    let Some((position, total)) = value.split_once('/') else {
        return (first_unsigned_number(value), None);
    };
    (
        first_unsigned_number(position),
        first_unsigned_number(total),
    )
}

pub fn first_unsigned_number(value: &str) -> Option<String> {
    let digits = value
        .chars()
        .skip_while(|ch| !ch.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect::<String>();
    (!digits.is_empty()).then_some(digits)
}

pub fn format_id3_timestamp(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value.len() >= 4 && value.chars().take(4).all(|ch| ch.is_ascii_digit()) {
        return Some(value.to_string());
    }

    chrono::NaiveDate::parse_from_str(value, "%b %e, %Y")
        .ok()
        .map(|date| date.format("%Y-%m-%d").to_string())
}

pub fn format_id3_duration_ms(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value.chars().all(|ch| ch.is_ascii_digit()) {
        return Some(value.to_string());
    }

    let parts = value.split(':').collect::<Vec<_>>();
    let seconds = match parts.as_slice() {
        [minutes, seconds] => minutes
            .trim()
            .parse::<i64>()
            .ok()?
            .checked_mul(60)?
            .checked_add(seconds.trim().parse::<i64>().ok()?)?,
        [hours, minutes, seconds] => hours
            .trim()
            .parse::<i64>()
            .ok()?
            .checked_mul(3600)?
            .checked_add(minutes.trim().parse::<i64>().ok()?.checked_mul(60)?)?
            .checked_add(seconds.trim().parse::<i64>().ok()?)?,
        _ => return None,
    };
    seconds
        .checked_mul(1000)
        .map(|duration| duration.to_string())
}

/// The URL part of a value: the text before a " · " label. The `APIC`
/// value can also be a local path, so this function does not check the
/// scheme.
pub fn format_id3_url(value: &str) -> Option<String> {
    let url = value.split('·').next().map(str::trim).unwrap_or(value);
    (!url.is_empty()).then(|| url.to_string())
}

/// ADR 0080 Decision 8: a URL frame other than `WOAR` and `WOAF` holds one
/// plain `http` or `https` URL (`web_url_value`), with no label text.
pub fn format_id3_web_url(value: &str) -> Option<String> {
    web_url_value(&format_id3_url(value)?)
}

/// ADR 0080 Decision 8: `WOAR` and `WOAF` hold one plain URL, with no label
/// text before it. The value is the read value of the website link
/// (`web_link_read_value`), so a host with no scheme gets `https://`.
pub fn format_id3_website_url(value: &str) -> Option<String> {
    web_link_read_value(&format_id3_url(value)?)
}

/// The frame that holds the artwork URL (ADR 0080 Decision 9).
const PODCAST_IMAGE_FRAME: &str = "TXXX:Podcast Image";

/// The longest value that `PODCAST_IMAGE_FRAME` accepts (ADR 0080
/// Decision 9).
const MUSICINDEX_IMAGE_URL_MAX_CHARS: usize = 2048;

/// ADR 0080 Decision 9: `TXXX:Podcast Image` holds one plain `http` or
/// `https` URL of 2,048 characters or fewer. A relative value, a value with
/// another scheme, and a longer value each give no frame. The scheme check
/// is `web_url_value`.
pub fn valid_musicindex_image_url(value: &str) -> Option<String> {
    let url = value.trim();
    if url.chars().count() > MUSICINDEX_IMAGE_URL_MAX_CHARS {
        return None;
    }
    web_url_value(url)
}

/// ADR 0114: the crate owns `TLEN` (musicindex ADR 0101 R-TAG-11), so HitIt
/// stages no `TLEN` edit.
pub fn id3v24_drag_copy_frame_is_writable(frame_label: &str) -> bool {
    frame_label != "TLEN" && id3v24_edit_label_is_writable(frame_label)
}

pub fn pending_id3_conflict_descriptions(edits: &BTreeMap<String, PendingId3Edit>) -> Vec<String> {
    let mut by_target = BTreeMap::<String, Vec<&PendingId3Edit>>::new();
    for edit in edits.values() {
        by_target
            .entry(pending_id3_effective_target_key(edit))
            .or_default()
            .push(edit);
    }

    by_target
        .into_iter()
        .filter_map(|(target, edits)| {
            if edits
                .first()
                .is_some_and(|edit| pending_id3_values_are_mergeable(&edit.frame))
            {
                return None;
            }
            let values = edits
                .iter()
                .filter_map(|edit| normalized_compare_value(Some(&edit.value)))
                .collect::<BTreeSet<_>>();
            if values.len() < 2 {
                return None;
            }
            let fields = edits
                .iter()
                .map(|edit| edit.field.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!("{target} ({fields})"))
        })
        .collect()
}

pub fn pending_id3_edits_for_apply(edits: &BTreeMap<String, PendingId3Edit>) -> Vec<Id3v24Edit> {
    let mut by_target = BTreeMap::<String, Id3v24Edit>::new();
    // ADR 0114 Invariant: no write path sends a `TLEN` edit to the crate.
    for edit in edits.values().filter(|edit| edit.frame != "TLEN") {
        let target = pending_id3_effective_target_key(edit);
        if pending_id3_values_are_mergeable(&edit.frame) {
            if let Some(existing) = by_target.get_mut(&target) {
                existing.value = merge_joined_values(&existing.value, &edit.value);
                continue;
            }
        }
        by_target.entry(target).or_insert_with(|| Id3v24Edit {
            frame_label: edit.frame.clone(),
            value: edit.value.clone(),
        });
    }
    by_target.into_values().collect()
}

pub fn pending_id3_values_are_mergeable(frame_label: &str) -> bool {
    matches!(id3_frame_base(frame_label), "TMCL" | "TIPL")
}

pub fn merge_joined_values(existing: &str, incoming: &str) -> String {
    let mut seen = BTreeSet::new();
    existing
        .split(" / ")
        .chain(incoming.split(" / "))
        .filter_map(|value| normalized_compare_value(Some(value)))
        .filter(|value| seen.insert(value.to_ascii_lowercase()))
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn pending_id3_effective_target_key(edit: &PendingId3Edit) -> String {
    let frame_id = id3_frame_base(&edit.frame).to_ascii_uppercase();
    match frame_id.as_str() {
        "WCOM" | "WOAR" | "COMM" => {
            let value = normalized_compare_value(Some(&edit.value)).unwrap_or_default();
            format!(
                "{}:{}",
                pending_id3_target_key(&edit.frame),
                value.to_ascii_lowercase()
            )
        }
        _ => pending_id3_target_key(&edit.frame),
    }
}

pub fn pending_id3_target_key(frame_label: &str) -> String {
    let frame_id = id3_frame_base(frame_label).to_ascii_uppercase();
    match frame_id.as_str() {
        "TXXX" | "WXXX" | "UFID" | "COMM" | "USLT" | "SYLT" => {
            let descriptor = normalized_id3_descriptor_key(frame_label);
            format!("{frame_id}:{descriptor}")
        }
        _ => frame_id,
    }
}

/// Where a given ID3 frame would land in `format`'s tag scheme.
///
/// Returns `None` if the format has no destination — the caller should not
/// auto-stage an edit it can't persist (e.g. TIPL/TMCL/TLEN on Vorbis).
///
/// MP4 always returns `Some` because we fall back to a freeform `----:`
/// atom for any unknown ID3 frame.
pub fn frame_destination_for_format(
    frame_label: &str,
    format: crate::audio_format::AudioFormat,
) -> Option<String> {
    use crate::audio_format::AudioFormat;
    use musicindex_tags::field::TagFieldId;

    let field = TagFieldId::from_id3_label(frame_label);
    match format {
        AudioFormat::Mp3 => Some(pending_id3_target_key(frame_label)),
        AudioFormat::Flac | AudioFormat::OggVorbis | AudioFormat::OggOpus => field.vorbis_key(),
        AudioFormat::Mp4 => Some(
            field
                .mp4_atom()
                .map(str::to_string)
                .unwrap_or_else(|| format!("----:com.apple.iTunes:{}", frame_label)),
        ),
        AudioFormat::Wav => None,
    }
}

pub fn sanitize_id3_text(value: &str) -> String {
    value.replace('\0', " ").trim().to_string()
}

pub fn id3_values_for_frame(
    result: &TagCompareResult,
    frame_id: &str,
    needles: &[&str],
) -> Option<String> {
    let values = result
        .id3_fields
        .iter()
        .filter(|field| id3_frame_base(&field.frame_id) == frame_id)
        .filter(|field| {
            let searchable = format!("{} {}", field.frame_id, field.value);
            needles_match(&searchable, needles)
        })
        .map(|field| field.value.clone())
        .collect::<Vec<_>>();
    join_values(&values)
}

/// ADR 0080 Decision 11: each license URL that the file holds, in the order of
/// the file. `WCOP` holds one URL for each frame. `TXXX:LICENSE` holds the
/// URLs of one frame in one value, joined as `join_values` joins them. A
/// value that two frames both hold appears once.
pub fn id3_license_urls(result: &TagCompareResult) -> Vec<String> {
    let mut urls = Vec::<String>::new();
    for field in &result.id3_fields {
        let values = if id3_frame_base(&field.frame_id) == LICENSE_URL_FRAME {
            vec![field.value.trim().to_string()]
        } else if field.frame_id.eq_ignore_ascii_case(LICENSE_LIST_FRAME) {
            split_license_list(&field.value)
        } else {
            continue;
        };
        for value in values {
            if !value.is_empty() && !urls.contains(&value) {
                urls.push(value);
            }
        }
    }
    urls
}

/// ADR 0080 Decision 11: the compare counts the RSS license URL as equal when
/// `WCOP` or `TXXX:LICENSE` holds it. Then the file value to compare is the
/// RSS value. Otherwise it is the joined value of the file.
fn license_url_compare_value(
    rss_value: Option<&str>,
    file_value: Option<String>,
    result: &TagCompareResult,
) -> Option<String> {
    let rss =
        rss_value.and_then(|value| normalized_field_compare_value("License URL", Some(value)));
    let held = rss.is_some_and(|rss| {
        id3_license_urls(result).iter().any(|url| {
            normalized_field_compare_value("License URL", Some(url)).as_deref()
                == Some(rss.as_str())
        })
    });
    if held {
        rss_value.map(str::to_string)
    } else {
        file_value
    }
}

/// The value of the field whose full label, including its descriptor,
/// matches `frame_label`. Unlike [`id3_values_for_frame`], this makes no
/// substring guess: it keeps two owners of the same base frame, such as
/// `COMM:Podcast Description` and `COMM:Podcast Feed Description`,
/// from matching each other's needles (ADR 0080 Decision 5).
fn id3_exact_frame_value(result: &TagCompareResult, frame_label: &str) -> Option<String> {
    let values = result
        .id3_fields
        .iter()
        .filter(|field| field.frame_id.eq_ignore_ascii_case(frame_label))
        .map(|field| field.value.clone())
        .collect::<Vec<_>>();
    join_values(&values)
}

fn id3_values_for_target_key(result: &TagCompareResult, target_key: &str) -> Option<String> {
    let values = result
        .id3_fields
        .iter()
        .filter(|field| pending_id3_target_key(&field.frame_id) == target_key)
        .filter_map(|field| normalized_compare_value(Some(&field.value)))
        .collect::<Vec<_>>();
    join_values(&values)
}

fn id3_grouped_frame_lines(result: &TagCompareResult, frame_labels: &[&str]) -> Vec<String> {
    frame_labels
        .iter()
        .filter_map(|frame_label| {
            id3_values_for_target_key(result, &pending_id3_target_key(frame_label))
                .map(|value| format!("{frame_label}: {value}"))
        })
        .collect()
}

pub fn id3_tempo_values(result: &TagCompareResult) -> Option<String> {
    join_line_values(&id3_grouped_frame_lines(result, tempo_id3_frame_labels()))
}

pub fn tempo_id3_frame_labels() -> &'static [&'static str] {
    &["TBPM", "TXXX:IBPM", "TXXX:tempo", "TXXX:bpm"]
}

pub fn grouped_id3_frame_keys(field: &str) -> Vec<String> {
    grouped_id3_frame_labels(field)
        .into_iter()
        .flat_map(|frames| frames.iter())
        .map(|frame| pending_id3_target_key(frame))
        .collect()
}

pub fn grouped_id3_frame_labels(field: &str) -> Option<&'static [&'static str]> {
    match field {
        "Tempo" => Some(tempo_id3_frame_labels()),
        "Title" => Some(&["TIT2", "TSOT"]),
        "Artist" => Some(&["TPE1", "TSOP"]),
        "Album/Feed" => Some(&["TALB", "TSOA"]),
        _ => None,
    }
}

pub fn id3_sort_order_values(field: &str, result: &TagCompareResult) -> Option<String> {
    let frame_labels = match field {
        "Title" => ["TIT2", "TSOT"].as_slice(),
        "Artist" => ["TPE1", "TSOP"].as_slice(),
        "Album/Feed" => ["TALB", "TSOA"].as_slice(),
        _ => return None,
    };
    let sort_targets = frame_labels
        .iter()
        .skip(1)
        .map(|frame| pending_id3_target_key(frame))
        .collect::<BTreeSet<_>>();
    let has_sort_order = result
        .id3_fields
        .iter()
        .any(|field| sort_targets.contains(&pending_id3_target_key(&field.frame_id)));
    has_sort_order.then(|| join_line_values(&id3_grouped_frame_lines(result, frame_labels)))?
}

fn contributor_entries_from_serialized(value: &str) -> Vec<(String, String)> {
    value
        .split(" / ")
        .filter_map(involved_people_entry)
        .filter_map(|(role, name)| contributor_entry(&role, &name))
        .collect()
}

fn contributor_entry(role: &str, name: &str) -> Option<(String, String)> {
    let role = normalized_contributor_role(role)?;
    let name = normalized_compare_value(Some(name))?;
    Some((role, name))
}

pub fn id3_frame_base(frame_label: &str) -> &str {
    frame_label
        .split_once(':')
        .map_or(frame_label.trim(), |(base, _)| base.trim())
}

fn normalized_id3_descriptor_key(frame_label: &str) -> String {
    frame_label
        .split_once(':')
        .map_or("", |(_, descriptor)| descriptor)
        .chars()
        .map(|ch| {
            if ch == '\0' || ch.is_control() {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub fn needles_match(value: &str, needles: &[&str]) -> bool {
    if needles.is_empty() {
        return true;
    }
    let value = value.to_ascii_lowercase();
    needles
        .iter()
        .all(|needle| value.contains(&needle.to_ascii_lowercase()))
}

pub fn id3_txxx_needles(field: &str) -> &'static [&'static str] {
    match field {
        "RSS feed guid" => &["podcast", "feed", "guid"],
        "RSS track guid" => &["podcast", "item", "guid"],
        "MusicBrainz release" => &["musicbrainz", "album", "id"],
        "MusicBrainz release group" => &["musicbrainz", "release", "group", "id"],
        "Release country" => &["musicbrainz", "album", "release", "country"],
        "Release status" => &["musicbrainz", "album", "status"],
        "Barcode" => &["barcode"],
        "Release type" | "Release secondary types" => &["musicbrainz", "album", "type"],
        "Publisher" => &["v4v", "publisher"],
        "Nostr handle" | "RSS feed nostr handle" => &["nostr"],
        "Contributors" => &["podcast", "contributors"],
        "Value Routes" => &["podcast", "value", "routes"],
        "Podcast Image" => &["podcast", "image"],
        "License name" => &["podcast", "license"],
        _ => &[],
    }
}

pub fn id3_descriptor_needles(field: &str) -> &'static [&'static str] {
    match field {
        "Description" => &["podcast", "description"],
        "Transcript" | "Transcript text" => &["podcast", "transcript"],
        _ => &[],
    }
}

pub fn musicbrainz_equivalent_compare_field(field: &str) -> Option<&'static str> {
    match field {
        "Title" => Some("Title"),
        "Artist" => Some("Artist"),
        "Track #" => Some("Track #"),
        "Website" => Some("Website"),
        _ => None,
    }
}

pub fn comparison_source_value(result: &TagCompareResult, field: &str) -> Option<String> {
    result
        .rows
        .iter()
        .find(|row| row.field == field)
        .and_then(|row| drop_placeholder_source_text(row.source_value.clone()))
}

pub fn comparison_tag_value(result: &TagCompareResult, field: &str) -> Option<String> {
    result
        .rows
        .iter()
        .find(|row| row.field == field)
        .and_then(|row| row.tag_value.clone())
}

pub fn source_id_by_scheme(ids: Option<&[SourceEntityId]>, schemes: &[&str]) -> Option<String> {
    let ids = ids?;
    ids.iter().find_map(|id| {
        let scheme = id.scheme.as_deref()?.to_ascii_lowercase();
        if schemes.iter().any(|candidate| scheme == *candidate) {
            id.value.clone()
        } else {
            None
        }
    })
}

pub fn compare_optional_values(source: Option<&str>, target: Option<&str>) -> ComparisonStatus {
    let source = normalized_compare_value(source);
    let target = normalized_compare_value(target);
    match (&source, &target) {
        (Some(source), Some(target)) if source == target => ComparisonStatus::Match,
        (Some(_), Some(_)) => ComparisonStatus::Different,
        (Some(_), None) => ComparisonStatus::MissingTag,
        (None, Some(_)) => ComparisonStatus::MissingSource,
        (None, None) => ComparisonStatus::MissingBoth,
    }
}

pub fn compare_id3_field_values(
    field: &str,
    source: Option<&str>,
    target: Option<&str>,
) -> ComparisonStatus {
    if id3_presence_satisfies_field(field) {
        return match (
            normalized_compare_value(source),
            normalized_compare_value(target),
        ) {
            (Some(_), Some(_)) => ComparisonStatus::Match,
            (Some(_), None) => ComparisonStatus::MissingTag,
            (None, Some(_)) => ComparisonStatus::MissingSource,
            (None, None) => ComparisonStatus::MissingBoth,
        };
    }
    let source = normalized_field_compare_value(field, source);
    let target = normalized_field_compare_value(field, target);
    if matches!(field, "Track #" | "Disc #") {
        return compare_optional_values(
            source.as_deref().map(leading_number),
            target.as_deref().map(leading_number),
        );
    }
    match (&source, &target) {
        (Some(source), Some(target)) if source == target => ComparisonStatus::Match,
        (Some(_), Some(_)) => ComparisonStatus::Different,
        (Some(_), None) => ComparisonStatus::MissingTag,
        (None, Some(_)) => ComparisonStatus::MissingSource,
        (None, None) => ComparisonStatus::MissingBoth,
    }
}

/// Return the number before a slash for the ADR 0080 Decision 3 scan and grid (task 017).
pub(crate) fn leading_number(value: &str) -> &str {
    value.split('/').next().unwrap_or_default().trim()
}

pub fn id3_presence_satisfies_field(field: &str) -> bool {
    matches!(field, "Artwork" | "Transcript" | "Transcript text")
}

pub fn normalized_field_compare_value(field: &str, value: Option<&str>) -> Option<String> {
    let value = normalized_compare_value(value)?;
    match field {
        "Release date" | "RSS item pubdate" => normalized_date_compare_value(&value),
        "Release year" => release_year_from_value(&value),
        // The two sides of a website row compare their read values, so a
        // file that HitIt wrote shows no difference (ADR 0080 Decision 3).
        "Website" | "RSS feed website" => normalized_url_compare_value(
            &embedded_url(&value)
                .and_then(|url| web_link_read_value(&url))
                .or_else(|| web_link_read_value(&value))
                .unwrap_or(value),
        ),
        "Funding" | "RSS feed funding" | "License URL" => normalized_url_compare_value(&value),
        "Contributors" => normalized_contributors_compare_value(&value),
        "Artist" | "Album artist" | "Lead performer" | "Composer" | "Lyricist" | "Conductor"
        | "Remixer" | "Original artist" | "Original lyricist" => {
            normalized_people_compare_value(&value)
        }
        field if performer_instrument_field(field).is_some() => {
            normalized_people_compare_value(&value)
        }
        _ => Some(value),
    }
}

fn normalized_date_compare_value(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(day) = value.get(..10).filter(|_| {
        value.chars().take(4).all(|ch| ch.is_ascii_digit())
            && value.as_bytes().get(4) == Some(&b'-')
            && value.as_bytes().get(7) == Some(&b'-')
    }) {
        return Some(day.to_string());
    }
    if value.len() == 4 && value.chars().all(|ch| ch.is_ascii_digit()) {
        return Some(value.to_string());
    }
    chrono::NaiveDate::parse_from_str(value, "%b %e, %Y")
        .ok()
        .map(|date| date.format("%Y-%m-%d").to_string())
        .or_else(|| Some(value.to_string()))
}

fn normalized_url_compare_value(value: &str) -> Option<String> {
    Some(
        embedded_url(value)
            .unwrap_or_else(|| value.trim().to_string())
            .trim_end_matches('/')
            .to_ascii_lowercase(),
    )
}

fn normalized_people_compare_value(value: &str) -> Option<String> {
    let mut values = split_joined_metadata_values(value)
        .into_iter()
        .flat_map(|part| {
            part.split(" / ")
                .filter_map(|value| {
                    let value = involved_people_entry(value)
                        .map_or_else(|| value.trim().to_string(), |(_role, name)| name);
                    normalized_person_compare_key(&value)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    if values.is_empty() {
        normalized_person_compare_key(value)
    } else {
        values.sort_unstable();
        values.dedup();
        Some(values.join("/"))
    }
}

fn normalized_contributors_compare_value(value: &str) -> Option<String> {
    let mut grouped = BTreeMap::<String, BTreeSet<String>>::new();
    for (role, name) in contributor_entries_from_serialized(value) {
        let Some(name_key) = normalized_person_compare_key(&name) else {
            continue;
        };
        let Some(role_key) = normalized_compare_value(Some(&role)) else {
            continue;
        };
        grouped.entry(name_key).or_default().insert(role_key);
    }
    if grouped.is_empty() {
        return normalized_compare_value(Some(value));
    }
    Some(
        grouped
            .into_iter()
            .map(|(name, roles)| {
                format!("{name}:{}", roles.into_iter().collect::<Vec<_>>().join(","))
            })
            .collect::<Vec<_>>()
            .join("/"),
    )
}

fn normalized_contributor_role(role: &str) -> Option<String> {
    let role = role.trim();
    if role.is_empty() {
        return None;
    }
    if let Some(instrument) = instrument_role(role) {
        return Some(instrument.to_string());
    }
    let role = role.to_ascii_lowercase();
    Some(
        classify_contributor_role(&role)
            .map_or(role.as_str(), |class| class.normalized)
            .to_string(),
    )
}

fn normalized_person_compare_key(value: &str) -> Option<String> {
    let value = value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    (!value.is_empty()).then_some(value)
}

pub fn release_year_from_value(value: &str) -> Option<String> {
    let year = value
        .chars()
        .collect::<Vec<_>>()
        .windows(4)
        .find_map(|window| {
            window
                .iter()
                .all(|ch| ch.is_ascii_digit())
                .then(|| window.iter().collect::<String>())
        })?;
    Some(year)
}

// Value summary helpers

pub fn summarize_contributors(contributors: &[Contributor]) -> Option<String> {
    if contributors.is_empty() {
        return None;
    }
    let mut by_name = BTreeMap::<String, Vec<String>>::new();
    for contributor in contributors {
        let Some(name) = contributor
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        let role = contributor.role.as_deref().map(str::trim).unwrap_or("");
        if role.is_empty() {
            by_name.entry(name.to_string()).or_default();
        } else {
            by_name
                .entry(name.to_string())
                .or_default()
                .push(role.to_string());
        }
    }
    Some(
        by_name
            .into_iter()
            .map(|(name, roles)| {
                if roles.is_empty() {
                    name
                } else {
                    format!("{name}: {}", roles.join(", "))
                }
            })
            .collect::<Vec<_>>()
            .join(" · "),
    )
}

pub fn musicindex_contributors_id3_value(contributors: &[Contributor]) -> Option<String> {
    if contributors.is_empty() {
        return None;
    }
    let values = contributors
        .iter()
        .filter_map(|contributor| {
            let name = contributor
                .name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .filter(|name| !source_text_is_placeholder(name))?;
            let role = contributor
                .role
                .as_deref()
                .map(str::trim)
                .filter(|role| !source_text_is_placeholder(role))
                .unwrap_or("contributor");
            Some(format!("{role}: {name}"))
        })
        .collect::<Vec<_>>();
    (!values.is_empty()).then(|| values.join(" / "))
}

pub fn contributor_id3_rows(contributors: &[Contributor]) -> Vec<(String, &'static str, String)> {
    let mut grouped = BTreeMap::<(String, &'static str), Vec<String>>::new();
    for contributor in contributors {
        let Some(name) = contributor
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .filter(|name| !source_text_is_placeholder(name))
        else {
            continue;
        };
        let role_raw = contributor.role.as_deref().unwrap_or("").trim();
        let role = if source_text_is_placeholder(role_raw) {
            ""
        } else {
            role_raw
        };
        if let Some(instrument) = instrument_role(role) {
            grouped
                .entry((format!("Performer [{instrument}]"), "TMCL"))
                .or_default()
                .push(name.to_string());
            continue;
        }
        let role_key = role.to_ascii_lowercase();
        let Some(target) = contributor_role_target(&role_key) else {
            continue;
        };
        if target.1 == "TIPL" {
            grouped
                .entry((target.0.to_string(), target.1))
                .or_default()
                .push(format!("{}: {name}", involved_people_role(&role_key)));
        } else {
            grouped
                .entry((target.0.to_string(), target.1))
                .or_default()
                .push(name.to_string());
        }
    }
    grouped
        .into_iter()
        .map(|((field, frame), names)| (field, frame, names.join(" / ")))
        .collect()
}

/// The class of one credit role: its normalized name, and the ID3 field and
/// frame that it selects (ADR 0080 Decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContributorRoleClass {
    normalized: &'static str,
    field: &'static str,
    frame: &'static str,
}

/// Roles with the word `artist` that select `TPE1`. Each other role with
/// that word, for example `foley artist`, selects no frame.
const LEAD_ARTIST_ROLES: [&str; 6] = [
    "artist",
    "lead artist",
    "main artist",
    "featured artist",
    "recording artist",
    "solo artist",
];

/// The one classifier of a lowercase credit role. The frame, the normalized
/// role and the involved people role all read its result. The specific forms
/// come first, so `remixer` is not read as `mixer`.
fn classify_contributor_role(role: &str) -> Option<ContributorRoleClass> {
    const fn class(
        normalized: &'static str,
        field: &'static str,
        frame: &'static str,
    ) -> Option<ContributorRoleClass> {
        Some(ContributorRoleClass {
            normalized,
            field,
            frame,
        })
    }
    const INVOLVED: &str = "Involved people";
    match role {
        role if role.contains("original lyric") => {
            class("original lyricist", "Original lyricist", "TOLY")
        }
        role if role.contains("original artist") => {
            class("original artist", "Original artist", "TOPE")
        }
        role if role.contains("remix") => class("remixer", "Remixer", "TPE4"),
        role if role.contains("composer") || role.contains("composed") => {
            class("composer", "Composer", "TCOM")
        }
        role if role.contains("lyric") || role.contains("text writer") || role == "writer" => {
            class("lyricist", "Lyricist", "TEXT")
        }
        role if role.contains("album artist")
            || role.contains("band")
            || role.contains("group") =>
        {
            class("album artist", "Album artist", "TPE2")
        }
        role if role.contains("master") => class("mastering engineer", INVOLVED, "TIPL"),
        role if role.contains("mix") => class("mix engineer", INVOLVED, "TIPL"),
        role if role.contains("engineer") => class("engineer", INVOLVED, "TIPL"),
        role if role.contains("producer") => class("producer", INVOLVED, "TIPL"),
        role if role.contains("arranger") => class("arranger", INVOLVED, "TIPL"),
        role if role == "musician"
            || role.contains("lead")
            || role.contains("performer")
            || LEAD_ARTIST_ROLES.contains(&role) =>
        {
            class("musician", "Lead performer", "TPE1")
        }
        role if role.contains("conductor") => class("conductor", "Conductor", "TPE3"),
        _ => None,
    }
}

fn contributor_role_target(role: &str) -> Option<(&'static str, &'static str)> {
    classify_contributor_role(role).map(|class| (class.field, class.frame))
}

fn involved_people_role(role: &str) -> &'static str {
    classify_contributor_role(role)
        .filter(|class| class.frame == "TIPL")
        .map_or("involved person", |class| class.normalized)
}

fn instrument_role(role: &str) -> Option<&str> {
    let lower = role.trim().to_ascii_lowercase();
    if let Some(instrument) = lower
        .strip_prefix("performer [")
        .and_then(|value| value.strip_suffix(']'))
    {
        return canonical_instrument_role(instrument);
    }
    if let Some(instrument) = lower.strip_prefix("performer: ") {
        return canonical_instrument_role(instrument);
    }
    if let Some(instrument) = lower.strip_prefix("performer - ") {
        return canonical_instrument_role(instrument);
    }
    canonical_instrument_role(&lower)
}

fn canonical_instrument_role(role: &str) -> Option<&'static str> {
    match role {
        "vocal" | "vocals" | "vocalist" | "singer" => Some("vocals"),
        "guitar" | "guitars" | "guitarist" => Some("guitar"),
        "bass" | "bassist" | "bass guitar" => Some("bass"),
        "drum" | "drums" | "drummer" => Some("drums"),
        "keyboard" | "keyboards" | "keyboardist" => Some("keyboards"),
        "piano" | "pianist" => Some("piano"),
        "banjo" | "banjoist" => Some("banjo"),
        "violin" | "violinist" => Some("violin"),
        "cello" | "cellist" => Some("cello"),
        "saxophone" | "saxophonist" => Some("saxophone"),
        "trumpet" | "trumpeter" => Some("trumpet"),
        "percussion" | "percussionist" => Some("percussion"),
        _ => None,
    }
}

pub fn summarize_value_routes(routes: &[PaymentRoute]) -> Option<String> {
    if routes.is_empty() {
        return None;
    }
    serde_json::to_string(routes).ok()
}

pub fn audio_tags_value_routes(tags: &AudioTags) -> Option<&str> {
    let from_fields = tags.fields.iter().find_map(|field| {
        (canonical_musicindex_key(&field.frame_id) == Some(MUSICINDEX_VALUE_ROUTES_FIELD))
            .then_some(field.value.trim())
            .filter(|value| !value.is_empty())
    });
    if from_fields.is_some() {
        return from_fields;
    }

    tags.custom
        .get(PODCAST_VALUE_ROUTES_CUSTOM_KEY)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

pub fn audio_tags_have_ready_value_routes(tags: &AudioTags) -> bool {
    audio_tags_value_routes(tags).is_some_and(value_routes_json_is_ready)
}

pub fn value_routes_json_is_ready(value: &str) -> bool {
    serde_json::from_str::<Vec<PaymentRoute>>(value).is_ok_and(|routes| !routes.is_empty())
}

/// The route list of a value-routes frame, or `None` when the frame is not a
/// route list.
#[must_use]
pub fn parse_value_routes(value: &str) -> Option<Vec<PaymentRoute>> {
    serde_json::from_str::<Vec<PaymentRoute>>(value).ok()
}

/// ADR 0076 Decision 9: a file route differs from the stored route when the
/// recipient sets differ in any field. The recipient name counts, as the
/// operator decided on 2026-09-24. The recipient order does not count.
/// A missing `fee` is the namespace default `false`.
#[must_use]
pub fn payment_routes_equal(left: &[PaymentRoute], right: &[PaymentRoute]) -> bool {
    left.len() == right.len() && route_set(left) == route_set(right)
}

type RouteKey = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<u64>,
    bool,
    Option<String>,
    Option<String>,
);

fn route_set(routes: &[PaymentRoute]) -> Vec<RouteKey> {
    let text = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let mut keys = routes
        .iter()
        .map(|route| {
            (
                text(&route.recipient_name),
                text(&route.route_type).map(|route_type| route_type.to_ascii_lowercase()),
                text(&route.address),
                // Adding zero makes -0.0 equal to 0.0 before the bit compare.
                route.split.map(|split| (split + 0.0).to_bits()),
                route.fee.unwrap_or(false),
                text(&route.custom_key),
                text(&route.custom_value),
            )
        })
        .collect::<Vec<_>>();
    keys.sort();
    keys
}

fn canonical_musicindex_key(key: &str) -> Option<&'static str> {
    let normalized = normalize_key(frame_match_key(key));
    (normalize_key(frame_match_key(PODCAST_VALUE_ROUTES_FRAME)) == normalized)
        .then_some(MUSICINDEX_VALUE_ROUTES_FIELD)
}

fn frame_match_key(frame_label: &str) -> &str {
    frame_label
        .rsplit_once(':')
        .map_or(frame_label, |(_, key)| key)
}

fn normalize_key(key: &str) -> String {
    key.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

pub fn display_metadata_value(field: &str, value: &str) -> String {
    match field {
        "Contributors" => display_picard_people_list(value),
        "Value Routes" => display_value_routes(value),
        "Transcript" => display_embedded_text_summary(value, "Embedded synced transcript"),
        "Transcript text" => display_embedded_text_summary(value, "Embedded transcript"),
        _ => value.to_string(),
    }
}

pub fn display_picard_people_list(value: &str) -> String {
    let entries = grouped_contributor_entries(value);
    if entries.is_empty() {
        return value.to_string();
    }
    entries
        .into_iter()
        .map(|(name, roles)| {
            if roles.is_empty() {
                name
            } else {
                format!("{name}: {}", roles.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn display_contributor_tree(value: &str) -> Option<String> {
    let entries = grouped_contributor_entries(value);
    if entries.is_empty() {
        return None;
    }
    Some(
        entries
            .into_iter()
            .map(|(name, roles)| {
                if roles.is_empty() {
                    name
                } else {
                    let role_lines = roles
                        .into_iter()
                        .map(|role| format!("  - {role}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    format!("{name}\n{role_lines}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

pub fn display_value_routes(value: &str) -> String {
    display_pretty_json_tree(value).unwrap_or_else(|| value.to_string())
}

pub fn display_pretty_json_tree(value: &str) -> Option<String> {
    let json = serde_json::from_str::<serde_json::Value>(value).ok()?;
    serde_json::to_string_pretty(&json).ok()
}

fn display_embedded_text_summary(value: &str, label: &str) -> String {
    if value.starts_with("http://") || value.starts_with("https://") || value.starts_with('/') {
        return value.to_string();
    }
    let lines = value.lines().filter(|line| !line.trim().is_empty()).count();
    if lines == 0 {
        label.to_string()
    } else {
        format!("{label} ({lines} line{})", plural(lines))
    }
}

pub fn summarize_contributor_value(value: &str) -> Option<String> {
    let count = grouped_contributor_entries(value).len();
    match count {
        0 => None,
        1 => Some("1 contributor".into()),
        count => Some(format!("{count} contributors")),
    }
}

pub fn expanded_metadata_display_value<'a>(
    field: &str,
    raw_value: &'a str,
    display_value: &'a str,
) -> &'a str {
    match field {
        "Transcript" | "Transcript text" => raw_value,
        _ if display_value.is_empty() => raw_value,
        _ => display_value,
    }
}

pub fn expanded_metadata_display_string(
    field: &str,
    raw_value: &str,
    display_value: &str,
) -> String {
    match field {
        "Contributors" => {
            display_contributor_tree(raw_value).unwrap_or_else(|| display_value.to_string())
        }
        "Transcript" | "Transcript text" => raw_value.to_string(),
        _ if display_value.is_empty() => raw_value.to_string(),
        _ => display_value.to_string(),
    }
}

fn grouped_contributor_entries(value: &str) -> Vec<(String, Vec<String>)> {
    let mut grouped = BTreeMap::<String, Vec<String>>::new();
    for part in value.split(" / ") {
        let Some((role, name)) = part.split_once(": ") else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let role = role.trim();
        let roles = grouped.entry(name.to_string()).or_default();
        if !role.is_empty() && !roles.iter().any(|existing| existing == role) {
            roles.push(role.to_string());
        }
    }
    grouped.into_iter().collect()
}

fn plural(count: usize) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

pub fn selected_musicbrainz_candidate(
    frame_musicbrainz_selected: usize,
    result: &MusicBrainzLookupResult,
) -> Option<&MusicBrainzCandidate> {
    result
        .lookup
        .candidates
        .get(frame_musicbrainz_selected)
        .or_else(|| result.lookup.candidates.first())
}

pub fn id3_header_title(result: &TagCompareResult) -> String {
    result
        .rows
        .iter()
        .find(|row| row.field == "Title")
        .and_then(|row| row.tag_value.clone())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "Embedded id3".into())
}

// General helpers

pub fn entity_key(entity_type: &str, entity_id: &str) -> String {
    format!("{entity_type}:{entity_id}")
}

pub fn feed_title(feed: &Feed) -> String {
    feed.title
        .clone()
        .or_else(|| feed.feed_guid.clone())
        .unwrap_or_else(|| "Untitled".into())
}

pub fn track_title(track: &Track) -> String {
    track
        .title
        .clone()
        .or_else(|| track.track_guid.clone())
        .unwrap_or_else(|| "Untitled".into())
}

pub fn fmt_dur(secs: i32) -> String {
    crate::view_models::format::fmt_duration(i64::from(secs))
}

pub fn fmt_ms(ms: i64) -> String {
    fmt_dur((ms / 1000).try_into().unwrap_or(i32::MAX))
}

pub fn join_values(values: &[String]) -> Option<String> {
    if values.is_empty() {
        None
    } else {
        Some(values.join(" · "))
    }
}

pub fn join_line_values(values: &[String]) -> Option<String> {
    if values.is_empty() {
        None
    } else {
        Some(values.join("\n"))
    }
}

pub fn fmt_runtime(total_secs: i32) -> String {
    crate::view_models::format::fmt_runtime(total_secs)
}

pub fn fmt_date(ts: i64) -> Option<String> {
    crate::view_models::format::fmt_date(ts)
}

/// Formats a Unix timestamp as the date of a tag value, `YYYY-MM-DD`, for the day in UTC.
///
/// A tag value is data, not a display date: it must not change with the time zone or the
/// language of the computer. Do not use [`fmt_date`] for a value that a file receives
/// (R-DATE-1 applies only to dates on screen).
pub fn fmt_tag_date(ts: i64) -> Option<String> {
    chrono::DateTime::from_timestamp(ts, 0).map(|date| date.format("%Y-%m-%d").to_string())
}

pub fn id3_frame_version(frame_id: &str) -> Id3FrameVersion {
    let frame_id = id3_frame_base(frame_id);
    if frame_id.len() == 3 {
        return Id3FrameVersion::V22;
    }
    if matches!(
        frame_id,
        "ASPI"
            | "EQU2"
            | "RVA2"
            | "SEEK"
            | "SIGN"
            | "TDEN"
            | "TDOR"
            | "TDRC"
            | "TDRL"
            | "TDTG"
            | "TIPL"
            | "TMCL"
            | "TMOO"
            | "TPRO"
            | "TSOA"
            | "TSOP"
            | "TSOT"
            | "TSST"
    ) {
        return Id3FrameVersion::V24Only;
    }
    if matches!(
        frame_id,
        "CRM" | "EQUA" | "IPLS" | "RVAD" | "TDAT" | "TIME" | "TORY" | "TRDA" | "TSIZ" | "TYER"
    ) {
        return Id3FrameVersion::V23Only;
    }
    if ID3V24_FRAME_IDS.contains(&frame_id) {
        Id3FrameVersion::V23V24
    } else {
        Id3FrameVersion::Unknown
    }
}

pub fn id3_frame_hint(field: &str) -> Option<&'static str> {
    if performer_instrument_field(field).is_some() {
        return Some("TMCL");
    }
    match field {
        "Title" => Some("TIT2"),
        "Artist" => Some("TPE1"),
        "Album/Feed" => Some("TALB"),
        "Track #" => Some("TRCK"),
        "Publisher" => Some("TXXX:V4V_PUBLISHER"),
        "RSS feed guid" => Some("TXXX:Podcast Feed Guid"),
        "RSS track guid" => Some("TXXX:Podcast Item Guid"),
        "Nostr handle" | "RSS feed nostr handle" => Some("TXXX:RSS Nostr Handle"),
        "Label" => Some("TPUB"),
        // ADR 0080 Decision 2: the item page and the channel website are two
        // frames. Neither value goes in the other's frame.
        "Website" => Some("WOAF"),
        "RSS feed website" => Some("WOAR"),
        // ADR 0080 Decision 10: both funding rows compare against `WPAY`.
        "Funding" | "RSS feed funding" => Some("WPAY"),
        // ADR 0080 Decision 11.
        "License URL" => Some(LICENSE_URL_FRAME),
        "License name" => Some(LICENSE_NAME_FRAME),
        // ADR 0080 Decision 13.
        "Language" => Some("TLAN"),
        "Tempo" => Some("TBPM"),
        "Release date" => Some("TDRC"),
        "Release year" => Some("TYER"),
        "Duration" => Some("TLEN"),
        "Artwork" => Some("APIC"),
        "Podcast Image" => Some(PODCAST_IMAGE_FRAME),
        "Description" => Some("COMM:Podcast Description"),
        // ADR 0080 Decision 5: the channel description has its own frame,
        // used only when the item states none.
        "Album description" => Some("COMM:Podcast Feed Description"),
        "Transcript" => Some("SYLT:Podcast Transcript"),
        "Transcript text" => Some("USLT:Podcast Transcript"),
        "Contributors" => Some("TXXX:Podcast Contributors"),
        "Composer" => Some("TCOM"),
        "Lyricist" => Some("TEXT"),
        "Lead performer" => Some("TPE1"),
        "Album artist" => Some("TPE2"),
        "Conductor" => Some("TPE3"),
        "Remixer" => Some("TPE4"),
        "Original artist" => Some("TOPE"),
        "Original lyricist" => Some("TOLY"),
        "Involved musicians" => Some("TMCL"),
        "Value Routes" => Some("TXXX:Podcast Value Routes"),
        "MusicBrainz recording" => Some("UFID:http://musicbrainz.org"),
        "MusicBrainz release" => Some("TXXX:MusicBrainz Album Id"),
        "MusicBrainz release group" => Some("TXXX:MusicBrainz Release Group Id"),
        "Release country" => Some("TXXX:MusicBrainz Album Release Country"),
        "Release status" => Some("TXXX:MusicBrainz Album Status"),
        "Barcode" => Some("TXXX:BARCODE"),
        "Release type" | "Release secondary types" => Some("TXXX:MusicBrainz Album Type"),
        "Media" => Some("TMED"),
        "Disc #" => Some("TPOS"),
        "Disc subtitle" => Some("TSST"),
        "Total tracks" => Some("TRCK"),
        "ISRC" => Some("TSRC"),
        _ => None,
    }
}

pub fn id3_frame_is_summarized(frame_id: &str) -> bool {
    matches!(frame_id, "TIT2" | "TPE1" | "TALB" | "TRCK")
}

pub fn format_track_slash_total(track: Option<&str>, total: Option<&str>) -> Option<String> {
    match (track, total) {
        (Some(t), Some(tot)) => {
            let position = t.split_once('/').map_or(t, |(head, _)| head);
            Some(format!("{position}/{tot}"))
        }
        (Some(t), None) => Some(t.to_string()),
        (None, Some(tot)) => Some(format!("/{tot}")),
        (None, None) => None,
    }
}

pub fn metadata_drag_value(
    row_id: String,
    field: String,
    frame: String,
    target_existing_value: Option<String>,
    value: String,
    source: MetadataColumn,
) -> MetadataDragValue {
    MetadataDragValue {
        row_id,
        field,
        frame,
        target_existing_value,
        value,
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        aligned_compare_rows, auto_populated_pending_id3_edits, compare_id3_field_values,
        compare_track_rows, contributor_id3_rows, display_contributor_tree, display_metadata_value,
        expand_woar_metadata_rows, expanded_metadata_display_string,
        expanded_metadata_display_value, feed_publication_pubdate, feed_release_pubdate,
        id3_frame_base, musicindex_contributors_id3_value, musicindex_release_date,
        pending_id3_edits_for_apply, pending_id3_target_key, sanitize_track_context_source_text,
        source_text_is_placeholder, summarize_contributor_value, track_metadata_rows,
        track_release_pubdate, MetadataGridRow, TagCompareResult, TrackContext,
    };
    use std::collections::{BTreeMap, BTreeSet};

    use crate::api::{
        Contributor, Feed, SourceEntityId, SourceEntityLink, SourceReleaseClaim, Track,
    };
    use crate::audio_tags::{read_audio_tags, write_id3v24_edits, AudioTags, Id3v24Edit};
    use crate::musicbrainz::{
        MusicBrainzCandidate, MusicBrainzRelationOwner, MusicBrainzUrlRelation,
    };
    use crate::track_compare::{ComparisonRow, ComparisonStatus};

    /// A tag can hold any text. Byte 10 of this date is inside `é`.
    #[test]
    fn a_date_with_a_character_at_the_cut_does_not_stop_the_app() {
        assert_eq!(
            super::normalized_date_compare_value("2024-01-1é").as_deref(),
            Some("2024-01-1é")
        );
        assert_eq!(
            super::normalized_date_compare_value("2024-01-10é").as_deref(),
            Some("2024-01-10")
        );
    }

    #[test]
    fn adr_0080_task_017_track_number_compares_its_number() {
        assert_eq!(
            compare_id3_field_values("Track #", Some("1/6"), Some("1")),
            ComparisonStatus::Match
        );
        assert_eq!(
            compare_id3_field_values("Track #", Some("2/6"), Some("1")),
            ComparisonStatus::Different
        );
    }

    /// R46-02: `TrackContext::feed_url` gives the feed address of a context
    /// with a feed, and `None` for a context without a feed or with an
    /// empty address (ADR 0075 packet 046).
    #[test]
    fn adr_0075_undeclared_fields_r46_02_track_context_feed_url_reads_feed_address() {
        let with_feed = TrackContext::new(
            Track::default(),
            Some(Feed {
                feed_url: Some("https://example.test/feed.xml".into()),
                ..Feed::default()
            }),
        );
        assert_eq!(with_feed.feed_url(), Some("https://example.test/feed.xml"));

        let empty_address = TrackContext::new(
            Track::default(),
            Some(Feed {
                feed_url: Some(String::new()),
                ..Feed::default()
            }),
        );
        assert_eq!(empty_address.feed_url(), None);

        let no_feed = TrackContext::new(Track::default(), None);
        assert_eq!(no_feed.feed_url(), None);
    }

    #[test]
    fn id3_target_keys_normalize_descriptor_control_chars() {
        assert_eq!(
            pending_id3_target_key("TXXX: \0Podcast Contributors\t"),
            "TXXX:podcast contributors"
        );
        assert_eq!(id3_frame_base(" TXXX : descriptor "), "TXXX");
    }

    #[test]
    fn contributor_values_display_as_grouped_name_role_lines() {
        let value = "guitarist: Alice / musician: Alice / audio engineer: Bob";
        assert_eq!(
            display_metadata_value("Contributors", value),
            "Alice: guitarist, musician\nBob: audio engineer"
        );
        assert_eq!(
            summarize_contributor_value(value).as_deref(),
            Some("2 contributors")
        );
    }

    #[test]
    fn contributor_tree_displays_people_with_indented_roles() {
        let value = "guitarist: Alice / musician: Alice / audio engineer: Bob";
        assert_eq!(
            display_contributor_tree(value).as_deref(),
            Some("Alice\n  - guitarist\n  - musician\nBob\n  - audio engineer")
        );
        assert_eq!(
            expanded_metadata_display_string("Contributors", value, "2 contributors"),
            "Alice\n  - guitarist\n  - musician\nBob\n  - audio engineer"
        );
    }

    #[test]
    fn contributor_tree_falls_back_for_unstructured_values() {
        assert_eq!(display_contributor_tree("Alice and Bob"), None);
        assert_eq!(
            expanded_metadata_display_string("Contributors", "Alice and Bob", "Alice and Bob"),
            "Alice and Bob"
        );
    }

    #[test]
    fn expanded_transcript_uses_raw_text() {
        assert_eq!(
            expanded_metadata_display_value(
                "Transcript text",
                "line one\nline two",
                "Embedded transcript (2 lines)"
            ),
            "line one\nline two"
        );
    }

    #[test]
    fn source_placeholder_detection_covers_multiline_ellipsis_payloads() {
        assert!(source_text_is_placeholder("..."));
        assert!(source_text_is_placeholder("\u{2026}"));
        assert!(source_text_is_placeholder("...\n...\n..."));
        assert!(source_text_is_placeholder(" . . . \n \u{2026} "));
        assert!(source_text_is_placeholder("<p>...</p><p>...</p>"));
        assert!(source_text_is_placeholder("&hellip;"));
        assert!(source_text_is_placeholder("&#8230;"));
        assert!(source_text_is_placeholder("&nbsp;<br />..."));
        assert!(source_text_is_placeholder("\u{200B}...\u{200B}"));
        assert!(!source_text_is_placeholder(
            "All music by Emily Whitehurst."
        ));
        assert!(!source_text_is_placeholder("... real text"));
        assert!(!source_text_is_placeholder("<p>Real text ...</p>"));
        assert!(!source_text_is_placeholder("<3>"));
    }

    #[test]
    fn sanitize_track_context_source_text_clears_placeholder_display_facts() {
        let mut context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                feed_title: Some("...".into()),
                title: Some("...\n...\n...".into()),
                description: Some(" . . . ".into()),
                enclosure_url: Some("...".into()),
                image_url: Some("...".into()),
                source_links: Some(vec![
                    SourceEntityLink {
                        link_type: Some("website".into()),
                        url: Some("...".into()),
                        ..Default::default()
                    },
                    SourceEntityLink {
                        link_type: Some("website".into()),
                        url: Some("https://example.test".into()),
                        ..Default::default()
                    },
                ]),
                source_ids: Some(vec![SourceEntityId {
                    scheme: Some("nostr_npub".into()),
                    value: Some("&hellip;".into()),
                    ..Default::default()
                }]),
                source_release_claims: Some(vec![SourceReleaseClaim {
                    claim_type: Some("description".into()),
                    claim_value: Some("<p>...</p><p>...</p>".into()),
                    ..Default::default()
                }]),
                ..Default::default()
            },
            feed: Some(Feed {
                title: Some("...".into()),
                feed_url: Some("...".into()),
                description: Some("Real feed description".into()),
                source_links: Some(vec![SourceEntityLink {
                    link_type: Some("website".into()),
                    url: Some("\u{2026}".into()),
                    ..Default::default()
                }]),
                source_ids: Some(vec![SourceEntityId {
                    scheme: Some("nostr_npub".into()),
                    value: Some("npub1real".into()),
                    ..Default::default()
                }]),
                source_release_claims: Some(vec![SourceReleaseClaim {
                    claim_type: Some("description".into()),
                    claim_value: Some("Feed source description".into()),
                    ..Default::default()
                }]),
                ..Default::default()
            }),
        };

        sanitize_track_context_source_text(&mut context);

        assert_eq!(context.track.feed_title, None);
        assert_eq!(context.track.title, None);
        assert_eq!(context.track.description, None);
        assert_eq!(context.track.enclosure_url, None);
        assert_eq!(context.track.image_url, None);
        assert_eq!(
            context
                .track
                .source_links
                .as_deref()
                .and_then(|links| links.first())
                .and_then(|link| link.url.as_deref()),
            Some("https://example.test")
        );
        assert_eq!(
            context
                .track
                .source_ids
                .as_deref()
                .and_then(|ids| ids.first())
                .and_then(|id| id.value.as_deref()),
            None
        );
        assert_eq!(
            context
                .track
                .source_release_claims
                .as_deref()
                .and_then(|claims| claims.first())
                .and_then(|claim| claim.claim_value.as_deref()),
            None
        );
        let feed = context.feed.as_ref().expect("feed remains present");
        assert_eq!(feed.title, None);
        assert_eq!(feed.feed_url, None);
        assert_eq!(feed.description.as_deref(), Some("Real feed description"));
        assert!(feed.source_links.as_deref().is_none_or(<[_]>::is_empty));
        assert_eq!(
            feed.source_ids
                .as_deref()
                .and_then(|ids| ids.first())
                .and_then(|id| id.value.as_deref()),
            Some("npub1real")
        );
        assert_eq!(
            feed.source_release_claims
                .as_deref()
                .and_then(|claims| claims.first())
                .and_then(|claim| claim.claim_value.as_deref()),
            Some("Feed source description")
        );
    }

    #[test]
    fn adr_0080_image_compare_row_holds_only_the_value_that_the_writer_writes() {
        let valid = Track {
            image_url: Some("https://example.test/cover.gif".into()),
            ..Default::default()
        };
        let invalid = Track {
            image_url: Some("data:image/gif;base64,R0lGOD".into()),
            ..Default::default()
        };
        let tags = AudioTags::default();
        let image_source = |track: &Track| {
            compare_track_rows(track, None, &tags)
                .into_iter()
                .find(|row| row.field == "Podcast Image")
                .and_then(|row| row.source_value)
        };

        assert_eq!(
            image_source(&valid).as_deref(),
            Some("https://example.test/cover.gif")
        );
        assert_eq!(
            image_source(&invalid),
            None,
            "ADR 0080 Decision 3: the compare row must not expect a value that the writer omits"
        );
    }

    #[test]
    fn compare_track_rows_drop_placeholder_source_values() {
        let track = Track {
            title: Some("...\n...\n...".into()),
            track_artist: Some("\u{2026}".into()),
            feed_title: Some(" . . . ".into()),
            publisher_text: Some("...".into()),
            ..Default::default()
        };
        let tags = AudioTags {
            title: Some("Embedded title".into()),
            ..Default::default()
        };

        let rows = compare_track_rows(&track, None, &tags);

        let title_row = rows
            .iter()
            .find(|row| row.field == "Title")
            .expect("embedded title keeps row visible");
        assert_eq!(title_row.source_value, None);
        assert_eq!(title_row.status, ComparisonStatus::MissingSource);
        assert!(
            rows.iter().all(|row| row
                .source_value
                .as_deref()
                .is_none_or(|value| !source_text_is_placeholder(value))),
            "compare rows must never carry placeholder source facts"
        );
    }

    #[test]
    fn aligned_compare_rows_refills_placeholder_result_sources_from_context() {
        let result = TagCompareResult {
            path: "track.flac".into(),
            rows: vec![
                ComparisonRow {
                    field: "Title",
                    source_value: Some("...".into()),
                    tag_value: Some("Embedded title".into()),
                    status: ComparisonStatus::Different,
                },
                ComparisonRow {
                    field: "Artist",
                    source_value: Some("\u{2026}".into()),
                    tag_value: None,
                    status: ComparisonStatus::MissingTag,
                },
                ComparisonRow {
                    field: "Album/Feed",
                    source_value: Some("...\n...\n...".into()),
                    tag_value: None,
                    status: ComparisonStatus::MissingTag,
                },
                ComparisonRow {
                    field: "Track #",
                    source_value: Some("...".into()),
                    tag_value: Some("3".into()),
                    status: ComparisonStatus::Different,
                },
            ],
            file_image: None,
            contributors: Vec::new(),
            value_routes: Vec::new(),
            id3_fields: Vec::new(),
            total_tracks: Some("18".into()),
            format: None,
        };
        let track_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                title: Some("The Platform".into()),
                track_artist: Some("HeyCitizen".into()),
                feed_title: Some("The Heycitizen Experience".into()),
                track_number: Some(3),
                duration_secs: Some(294),
                description: Some("HeyCitizen makes sounds.".into()),
                ..Default::default()
            },
            feed: Some(Feed {
                episode_count: Some(18),
                ..Default::default()
            }),
        };

        let rows = aligned_compare_rows(&result, &track_context, None, false, &BTreeSet::new());

        assert_eq!(
            data_row(&rows, "Title").and_then(|row| row.rss_value.as_deref()),
            Some("The Platform")
        );
        assert_eq!(
            data_row(&rows, "Artist").and_then(|row| row.rss_value.as_deref()),
            Some("HeyCitizen")
        );
        assert_eq!(
            data_row(&rows, "Album/Feed").and_then(|row| row.rss_value.as_deref()),
            Some("The Heycitizen Experience")
        );
        assert_eq!(
            data_row(&rows, "Track #").and_then(|row| row.rss_value.as_deref()),
            Some("3/18")
        );
        assert!(
            rows.iter()
                .filter_map(|row| match row {
                    MetadataGridRow::Data(row) => row.rss_value.as_deref(),
                    MetadataGridRow::Group(_) => None,
                })
                .all(|value| !source_text_is_placeholder(value)),
            "aligned metadata rows must not display placeholder RSS values"
        );
    }

    #[test]
    fn track_metadata_rows_drop_markup_placeholder_source_values() {
        let track_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                title: Some("<p>...</p><p>...</p>".into()),
                track_artist: Some("&hellip;".into()),
                release_artist: Some("Real artist".into()),
                feed_title: Some("&nbsp;<br />...".into()),
                publisher_text: Some("&#8230;".into()),
                description: Some("<p>...</p>".into()),
                ..Default::default()
            },
            feed: Some(Feed {
                title: Some("Real feed".into()),
                description: Some("Real feed description".into()),
                ..Default::default()
            }),
        };

        let rows = track_metadata_rows(&track_context, None, false);

        assert_eq!(
            data_row(&rows, "Title").and_then(|row| row.rss_value.as_deref()),
            None
        );
        assert_eq!(
            data_row(&rows, "Artist").and_then(|row| row.rss_value.as_deref()),
            None
        );
        assert_eq!(
            data_row(&rows, "Album artist").and_then(|row| row.rss_value.as_deref()),
            Some("Real artist")
        );
        assert_eq!(
            data_row(&rows, "Album/Feed").and_then(|row| row.rss_value.as_deref()),
            Some("Real feed")
        );
        assert_eq!(
            data_row(&rows, "Publisher").and_then(|row| row.rss_value.as_deref()),
            None
        );
        // ADR 0080 Decision 5: the item states a placeholder description, so
        // the "Description" row has none. The channel's real description
        // shows in its own "Album description" row instead.
        assert_eq!(
            data_row(&rows, "Description").and_then(|row| row.rss_value.as_deref()),
            None
        );
        assert_eq!(
            data_row(&rows, "Album description").and_then(|row| row.rss_value.as_deref()),
            Some("Real feed description")
        );
        assert!(
            rows.iter()
                .filter_map(|row| match row {
                    MetadataGridRow::Data(row) => row.rss_value.as_deref(),
                    MetadataGridRow::Group(_) => None,
                })
                .all(|value| !source_text_is_placeholder(value)),
            "track metadata rows must not display markup/entity placeholder source facts"
        );
    }

    #[test]
    fn track_metadata_rows_include_local_pubdate_and_explicit_true_only() {
        let track_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                pub_date: Some(1_712_275_200),
                explicit: Some(true),
                ..Default::default()
            },
            feed: None,
        };

        let rows = track_metadata_rows(&track_context, None, false);

        assert_eq!(
            data_row(&rows, "Release date").and_then(|row| row.rss_value.as_deref()),
            Some("2024-04-05")
        );
        assert_eq!(
            data_row(&rows, "Explicit").and_then(|row| row.rss_value.as_deref()),
            Some("Yes")
        );

        let clean_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                explicit: Some(false),
                ..Default::default()
            },
            feed: None,
        };
        let clean_rows = track_metadata_rows(&clean_context, None, false);
        assert!(
            data_row(&clean_rows, "Explicit").is_none(),
            "explicit metadata row should only render true state"
        );
    }

    /// R49-01 (ADR 0075 packet 049): a feed `release_date` claim with the
    /// path `oldest_item.pub_date` gives no feed release date. That path
    /// names an oldest-item date, not a release date.
    #[test]
    fn adr_0075_release_date_r49_01_oldest_item_path_gives_no_feed_release_date() {
        let feed = Feed {
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("release_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("oldest_item.pub_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(feed_release_pubdate(&feed), None);
    }

    /// R49-02 (ADR 0075 packet 049): a feed `release_date` claim with the
    /// path `feed.pub_date` gives no feed release date. The upstream parser
    /// can substitute `lastBuildDate` for that path, so it does not prove a
    /// release date.
    #[test]
    fn adr_0075_release_date_r49_02_feed_pub_date_path_gives_no_feed_release_date() {
        let feed = Feed {
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("release_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("feed.pub_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(feed_release_pubdate(&feed), None);
    }

    /// R49-03 (ADR 0075 packet 049): a feed gives no release date from its
    /// `release_date` scalar, its `oldest_item_at` scalar, or its tracks'
    /// publication dates. None of the three is proven release-date
    /// evidence.
    #[test]
    fn adr_0075_release_date_r49_03_feed_scalars_and_track_dates_give_no_release_date() {
        let feed = Feed {
            release_date: Some(1_672_531_200),
            oldest_item_at: Some(1_640_995_200),
            tracks: Some(vec![Track {
                pub_date: Some(1_600_000_000),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(feed_release_pubdate(&feed), None);
    }

    /// R49-04 (ADR 0075 packet 049): a track with its own date gives that
    /// date in the "Release date" row, even when its feed has a release
    /// date and an oldest item date of its own.
    #[test]
    fn adr_0075_release_date_r49_04_track_own_date_shows_in_release_date_row() {
        let track_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                pub_date: Some(1_704_067_200),
                ..Default::default()
            },
            feed: Some(Feed {
                release_date: Some(1_672_531_200),
                oldest_item_at: Some(1_640_995_200),
                ..Default::default()
            }),
        };
        let rows = track_metadata_rows(&track_context, None, false);
        assert_eq!(
            data_row(&rows, "Release date").and_then(|row| row.rss_value.as_deref()),
            Some("2024-01-01")
        );
    }

    /// R49-05 (ADR 0075 packet 049): a track without its own date, in a
    /// feed with an oldest item date, gives no "Release date" value. ADR
    /// 0075 section 4: a feed fact never becomes a track assertion.
    #[test]
    fn adr_0075_release_date_r49_05_track_without_own_date_shows_no_release_date_row() {
        let track_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track::default(),
            feed: Some(Feed {
                oldest_item_at: Some(1_640_995_200),
                ..Default::default()
            }),
        };
        let rows = track_metadata_rows(&track_context, None, false);
        assert_eq!(
            data_row(&rows, "Release date").and_then(|row| row.rss_value.as_deref()),
            None
        );
    }

    /// R49-06 (ADR 0075 packet 049): a `last_build_date` claim gives no
    /// date in any row. Its claim type is not `release_date`.
    #[test]
    fn adr_0075_release_date_r49_06_last_build_date_claim_gives_no_date() {
        let feed = Feed {
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("last_build_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("feed.last_build_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(feed_release_pubdate(&feed), None);

        let track_context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                source_release_claims: Some(vec![SourceReleaseClaim {
                    claim_type: Some("last_build_date".into()),
                    claim_value: Some("1704067200".into()),
                    extraction_path: Some("item.last_build_date".into()),
                    ..Default::default()
                }]),
                ..Default::default()
            },
            feed: Some(feed),
        };
        assert_eq!(musicindex_release_date(&track_context), None);
        let rows = track_metadata_rows(&track_context, None, false);
        assert_eq!(
            data_row(&rows, "Release date").and_then(|row| row.rss_value.as_deref()),
            None
        );
    }

    /// ADR 0075 packet 049, Track release dates: a track's own claim list
    /// can hold a copy of its feed's claims (`track_with_feed_defaults`).
    /// A copied claim with a known feed-only path must not become the
    /// track's own date.
    #[test]
    fn adr_0075_release_date_track_ignores_a_copied_feed_claim() {
        let track = Track {
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("release_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("oldest_item.pub_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(track_release_pubdate(&track), None);
    }

    /// R50-03 (ADR 0075 packet 050): the feed publication date prefers the
    /// RSS channel `pubDate`. Without it, a `release_date` claim with the
    /// path `feed.pub_date` supplies it. Without either, there is no
    /// publication date.
    #[test]
    fn adr_0075_feed_dates_r50_03_publication_date_prefers_rss_then_feed_pub_date_claim() {
        let feed_with_both = Feed {
            channel_pub_date: Some(1_758_369_600),
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("release_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("feed.pub_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(
            feed_publication_pubdate(&feed_with_both),
            Some(("Sep 20, 2025".to_string(), "RSS"))
        );

        let feed_with_claim_only = Feed {
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("release_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("feed.pub_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(
            feed_publication_pubdate(&feed_with_claim_only),
            Some(("Jan 1, 2024".to_string(), "Music Index"))
        );

        assert_eq!(feed_publication_pubdate(&Feed::default()), None);
    }

    /// R50-04 (ADR 0075 packet 050): a `release_date` claim with the path
    /// `oldest_item.pub_date` never gives the feed publication date. That
    /// path names an oldest-item date, not a publication date.
    #[test]
    fn adr_0075_feed_dates_r50_04_oldest_item_path_gives_no_publication_date() {
        let feed = Feed {
            source_release_claims: Some(vec![SourceReleaseClaim {
                claim_type: Some("release_date".into()),
                claim_value: Some("1704067200".into()),
                extraction_path: Some("oldest_item.pub_date".into()),
                ..Default::default()
            }]),
            ..Default::default()
        };
        assert_eq!(feed_publication_pubdate(&feed), None);
    }

    fn data_row<'a>(
        rows: &'a [MetadataGridRow],
        field: &str,
    ) -> Option<&'a super::AlignedCompareRow> {
        rows.iter().find_map(|row| match row {
            MetadataGridRow::Data(row) if row.field == field => Some(row),
            MetadataGridRow::Data(_) | MetadataGridRow::Group(_) => None,
        })
    }

    #[test]
    fn sanitize_track_context_strips_placeholder_contributor_names() {
        let mut context = TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track {
                source_contributors: Some(vec![
                    Contributor {
                        name: Some("...".into()),
                        role: Some("composer".into()),
                        ..Contributor::default()
                    },
                    Contributor {
                        name: Some("Alice".into()),
                        role: Some("\u{2026}".into()),
                        ..Contributor::default()
                    },
                    Contributor {
                        name: Some("Bob".into()),
                        role: Some("guitar".into()),
                        ..Contributor::default()
                    },
                ]),
                ..Default::default()
            },
            feed: Some(Feed {
                source_contributors: Some(vec![Contributor {
                    name: Some("&hellip;".into()),
                    role: Some("producer".into()),
                    ..Contributor::default()
                }]),
                ..Default::default()
            }),
        };

        sanitize_track_context_source_text(&mut context);

        let track_contributors = context
            .track
            .source_contributors
            .as_deref()
            .unwrap_or_default();
        assert_eq!(track_contributors.len(), 2);
        assert_eq!(track_contributors[0].name.as_deref(), Some("Alice"));
        assert_eq!(track_contributors[0].role, None);
        assert_eq!(track_contributors[1].name.as_deref(), Some("Bob"));
        assert_eq!(track_contributors[1].role.as_deref(), Some("guitar"));

        let feed_contributors = context
            .feed
            .as_ref()
            .and_then(|feed| feed.source_contributors.as_deref())
            .unwrap_or_default();
        assert!(
            feed_contributors.is_empty(),
            "placeholder-only feed contributor must be dropped at the merge boundary"
        );
    }

    #[test]
    fn contributor_id3_rows_skip_placeholder_names_and_roles() {
        let contributors = vec![
            Contributor {
                name: Some("...".into()),
                role: Some("composer".into()),
                ..Contributor::default()
            },
            Contributor {
                name: Some("Alice".into()),
                role: Some("<p>...</p>".into()),
                ..Contributor::default()
            },
            Contributor {
                name: Some("Bob".into()),
                role: Some("guitar".into()),
                ..Contributor::default()
            },
        ];

        let rows = contributor_id3_rows(&contributors);
        for (_, _, value) in &rows {
            assert!(
                !source_text_is_placeholder(value),
                "contributor row value must not be a placeholder: {value:?}"
            );
            assert!(
                !value.contains("..."),
                "contributor row must not surface raw ellipsis text: {value:?}"
            );
        }
        assert!(
            rows.iter()
                .any(|(field, _, value)| field == "Performer [guitar]" && value == "Bob"),
            "real contributor must survive placeholder filtering"
        );

        let summary = musicindex_contributors_id3_value(&contributors).unwrap_or_default();
        assert!(
            !source_text_is_placeholder(&summary),
            "contributor summary must not be a placeholder: {summary:?}"
        );
        assert!(
            !summary.contains("..."),
            "contributor summary must not surface raw ellipsis text: {summary:?}"
        );
        assert!(summary.contains("Alice"));
        assert!(summary.contains("Bob"));
    }

    /// ADR 0080 Decision 3: each credit role selects the frame that its name
    /// states. This table covers the forms that the classifier names.
    const ROLE_FRAME_TABLE: [(&str, Option<&str>, &str); 12] = [
        ("remixer", Some("TPE4"), "remixer"),
        ("original artist", Some("TOPE"), "original artist"),
        ("original lyricist", Some("TOLY"), "original lyricist"),
        ("foley artist", None, "foley artist"),
        ("artist", Some("TPE1"), "musician"),
        ("mix engineer", Some("TIPL"), "mix engineer"),
        ("mastering engineer", Some("TIPL"), "mastering engineer"),
        ("composer", Some("TCOM"), "composer"),
        ("lyricist", Some("TEXT"), "lyricist"),
        ("album artist", Some("TPE2"), "album artist"),
        ("conductor", Some("TPE3"), "conductor"),
        ("featured artist", Some("TPE1"), "musician"),
    ];

    fn frame_of_role(role: &str) -> Option<&'static str> {
        let contributors = vec![Contributor {
            name: Some("Name".into()),
            role: Some(role.into()),
            ..Contributor::default()
        }];
        let rows = contributor_id3_rows(&contributors);
        assert!(
            rows.len() <= 1,
            "one credit gives at most one row: {rows:?}"
        );
        rows.first().map(|(_, frame, _)| *frame)
    }

    #[test]
    fn adr_0080_credit_role_selects_the_frame_of_its_name() {
        for (role, frame, _) in ROLE_FRAME_TABLE {
            assert_eq!(
                frame_of_role(role),
                frame,
                "ADR 0080 Decision 3: the role {role:?} must select the frame {frame:?}. Fix classify_contributor_role in src/metadata.rs."
            );
        }
    }

    #[test]
    fn adr_0080_credit_role_name_and_frame_agree() {
        for (role, frame, normalized) in ROLE_FRAME_TABLE {
            assert_eq!(
                super::normalized_contributor_role(role).as_deref(),
                Some(normalized),
                "ADR 0080 Decision 3: the normalized role of {role:?} must be {normalized:?}. Read it from classify_contributor_role in src/metadata.rs."
            );
            if frame == Some("TIPL") {
                let contributors = vec![Contributor {
                    name: Some("Name".into()),
                    role: Some(role.into()),
                    ..Contributor::default()
                }];
                let rows = contributor_id3_rows(&contributors);
                assert_eq!(rows[0].2, format!("{normalized}: Name"));
            }
        }
    }

    /// The 70 roles of the Studio list (Studio ADR 0112, `roles.rs` of
    /// the Studio core, 7 of the group Music and 63 of the taxonomy, with
    /// `editor` in two groups), in
    /// lowercase as Studio writes them, with the expected frame of each.
    const STUDIO_ROLE_FRAMES: [(&str, Option<&str>); 70] = [
        ("band", Some("TPE2")),
        ("vocalist", Some("TMCL")),
        ("guitarist", Some("TMCL")),
        ("bassist", Some("TMCL")),
        ("drummer", Some("TMCL")),
        ("keyboardist", Some("TMCL")),
        ("musician", Some("TPE1")),
        ("director", None),
        ("assistant director", None),
        ("executive producer", Some("TIPL")),
        ("senior producer", Some("TIPL")),
        ("producer", Some("TIPL")),
        ("associate producer", Some("TIPL")),
        ("development producer", Some("TIPL")),
        ("creative director", None),
        ("host", None),
        ("co-host", None),
        ("guest host", None),
        ("guest", None),
        ("voice actor", None),
        ("narrator", None),
        ("announcer", None),
        ("reporter", None),
        ("author", None),
        ("editorial director", None),
        ("co-writer", None),
        ("writer", Some("TEXT")),
        ("songwriter", None),
        ("guest writer", None),
        ("story editor", None),
        ("managing editor", None),
        ("script editor", None),
        ("script coordinator", None),
        ("researcher", None),
        ("editor", None),
        ("fact checker", None),
        ("translator", None),
        ("transcriber", None),
        ("logger", None),
        ("studio coordinator", None),
        ("technical director", None),
        ("technical manager", None),
        ("audio engineer", Some("TIPL")),
        ("remote recording engineer", Some("TIPL")),
        ("post production engineer", Some("TIPL")),
        ("audio editor", None),
        ("sound designer", None),
        ("foley artist", None),
        ("composer", Some("TCOM")),
        ("theme music", None),
        ("music production", None),
        ("music contributor", None),
        ("production coordinator", None),
        ("booking coordinator", None),
        ("production assistant", None),
        ("content manager", None),
        ("marketing manager", None),
        ("sales representative", None),
        ("sales manager", None),
        ("graphic designer", None),
        ("cover art designer", None),
        ("social media manager", None),
        ("consultant", None),
        ("intern", None),
        ("camera operator", None),
        ("lighting designer", None),
        ("camera grip", None),
        ("assistant camera", None),
        ("editor", None),
        ("assistant editor", None),
    ];

    #[test]
    fn adr_0080_studio_roles_keep_their_frame_or_have_a_stated_result() {
        for (role, frame) in STUDIO_ROLE_FRAMES {
            assert_eq!(
                frame_of_role(role),
                frame,
                "ADR 0080 Decision 3: the Studio role {role:?} must select the frame {frame:?}. Fix classify_contributor_role in src/metadata.rs."
            );
        }
    }

    /// The ADR 0080 round trip. A file written with a credit of each table
    /// role reads back with the frame, and a second write adds no frame.
    #[test]
    fn adr_0080_credit_roles_round_trip_with_no_duplicate_frame() {
        let contributors = ROLE_FRAME_TABLE
            .iter()
            .enumerate()
            .map(|(index, (role, _, _))| Contributor {
                name: Some(format!("Person {index}")),
                role: Some((*role).into()),
                ..Contributor::default()
            })
            .collect::<Vec<_>>();
        let edits = contributor_id3_rows(&contributors)
            .into_iter()
            .map(|(_, frame, value)| crate::audio_tags::Id3v24Edit {
                frame_label: frame.into(),
                value,
            })
            .collect::<Vec<_>>();
        let temp = tempfile::NamedTempFile::new().expect("temp file");
        std::fs::write(temp.path(), b"not really an mp3").expect("write file");

        write_id3v24_edits(temp.path(), &edits).expect("first write");
        let first = read_audio_tags(temp.path()).expect("first read").fields;
        write_id3v24_edits(temp.path(), &edits).expect("second write");
        let second = read_audio_tags(temp.path()).expect("second read").fields;

        assert_eq!(first, second, "a repeated write must not duplicate a frame");
        for frame in ["TPE4", "TOPE", "TOLY", "TPE1", "TIPL"] {
            assert!(
                first.iter().any(|field| field.frame_id == frame),
                "the file must hold the frame {frame}: {first:?}"
            );
        }
        let remixer = first
            .iter()
            .find(|field| field.frame_id == "TPE4")
            .map(|field| field.value.as_str());
        assert_eq!(remixer, Some("Person 0"));
    }

    fn track_context_with_channel_website() -> TrackContext {
        TrackContext {
            rss_observation: None,
            observation_receipts: Vec::new(),
            provider_state: Default::default(),
            confirmed_labels: Vec::new(),
            track: Track::default(),
            feed: Some(Feed {
                source_links: Some(vec![SourceEntityLink {
                    link_type: Some("website".into()),
                    url: Some("https://example.test/feed".into()),
                    ..Default::default()
                }]),
                ..Default::default()
            }),
        }
    }

    /// R82-09: a round trip. A file written from a MusicBrainz selection (a
    /// release-group homepage and a license), read back and compared
    /// against the same lookup result, reports no difference for the rows
    /// this packet resolves to a frame.
    #[test]
    fn adr_0080_mb_round_trip_written_file_shows_no_difference() {
        let track_context = track_context_with_channel_website();
        let candidate = MusicBrainzCandidate {
            recording_id: "recording-id".into(),
            url_relations: vec![
                MusicBrainzUrlRelation {
                    relation_type: "official homepage".into(),
                    url: "https://mb.example/homepage".into(),
                    owner: MusicBrainzRelationOwner::ReleaseGroup,
                },
                MusicBrainzUrlRelation {
                    relation_type: "license".into(),
                    url: "https://creativecommons.example/by".into(),
                    owner: MusicBrainzRelationOwner::Release,
                },
            ],
            ..MusicBrainzCandidate::default()
        };

        let rows =
            expand_woar_metadata_rows(track_metadata_rows(&track_context, Some(&candidate), true));
        let pending =
            auto_populated_pending_id3_edits(&rows, &BTreeMap::new(), &BTreeSet::new(), None);
        let edits = pending_id3_edits_for_apply(&pending);

        let temp = tempfile::NamedTempFile::new().expect("temp file");
        std::fs::write(temp.path(), b"not really an mp3").expect("write file");
        write_id3v24_edits(temp.path(), &edits).expect("write edits");
        let tags = read_audio_tags(temp.path()).expect("read tags back");

        let result = TagCompareResult {
            path: temp.path().display().to_string(),
            rows: compare_track_rows(&track_context.track, track_context.feed.as_ref(), &tags),
            file_image: None,
            contributors: Vec::new(),
            value_routes: Vec::new(),
            id3_fields: tags.fields.clone(),
            total_tracks: None,
            format: None,
        };

        let compared = expand_woar_metadata_rows(aligned_compare_rows(
            &result,
            &track_context,
            Some(&candidate),
            true,
            &BTreeSet::new(),
        ));
        let data_rows = compared
            .iter()
            .filter_map(|row| match row {
                MetadataGridRow::Data(row) => Some(row),
                MetadataGridRow::Group(_) => None,
            })
            .collect::<Vec<_>>();

        let homepage_row = data_rows
            .iter()
            .find(|row| row.id3_value.as_deref() == Some("https://mb.example/homepage"))
            .expect("homepage row read back from the file");
        assert_ne!(
            homepage_row.id3_status,
            ComparisonStatus::Different,
            "the homepage row must report no difference: {homepage_row:?}"
        );

        let license_row = data_rows
            .iter()
            .find(|row| row.field == "License")
            .expect("License row");
        assert_eq!(
            license_row.id3_value.as_deref(),
            Some("https://creativecommons.example/by")
        );
        assert_ne!(
            license_row.id3_status,
            ComparisonStatus::Different,
            "the License row must report no difference: {license_row:?}"
        );
    }
    /// ADR 0080 Decision 11: the compare counts the RSS license URL as equal
    /// when `WCOP` or `TXXX:LICENSE` holds it, and as different when neither
    /// holds it. The MusicBrainz "License" row stays apart.
    #[test]
    fn adr_0080_license_url_row_is_equal_when_wcop_or_the_list_frame_holds_it() {
        let mut track_context = track_context_with_channel_website();
        track_context.track.license_url = Some("https://rss.example/by".into());
        track_context.track.license_text = Some("cc-by-4.0".into());
        let status_after_writing = |edits: &[(&str, &str)]| {
            let temp = tempfile::NamedTempFile::new().expect("temp file");
            std::fs::write(temp.path(), b"not really an mp3").expect("write file");
            let edits = edits
                .iter()
                .map(|(label, value)| Id3v24Edit {
                    frame_label: (*label).into(),
                    value: (*value).into(),
                })
                .collect::<Vec<_>>();
            write_id3v24_edits(temp.path(), &edits).expect("write edits");
            let tags = read_audio_tags(temp.path()).expect("read tags back");
            let result = TagCompareResult {
                path: temp.path().display().to_string(),
                rows: compare_track_rows(&track_context.track, track_context.feed.as_ref(), &tags),
                file_image: None,
                contributors: Vec::new(),
                value_routes: Vec::new(),
                id3_fields: tags.fields.clone(),
                total_tracks: None,
                format: None,
            };
            let rows = aligned_compare_rows(&result, &track_context, None, false, &BTreeSet::new());
            let status_of = |field: &str| {
                rows.iter().find_map(|row| match row {
                    MetadataGridRow::Data(row) if row.field == field => {
                        Some(row.id3_status.clone())
                    }
                    _ => None,
                })
            };
            (status_of("License URL"), status_of("License name"))
        };

        let (url, name) = status_after_writing(&[
            ("WCOP", "https://rss.example/by"),
            ("TXXX:Podcast License", "cc-by-4.0"),
        ]);
        assert_eq!(url, Some(ComparisonStatus::Match));
        assert_eq!(name, Some(ComparisonStatus::Match));

        let (url, _) = status_after_writing(&[(
            "TXXX:LICENSE",
            "https://other.example/license · https://rss.example/by",
        )]);
        assert_eq!(url, Some(ComparisonStatus::Match));

        let (url, _) = status_after_writing(&[("WCOP", "https://other.example/license")]);
        assert_eq!(url, Some(ComparisonStatus::Different));
    }

    /// ADR 0080 task 019 part A: the file side of the "Contributors" row reads
    /// `TXXX:Podcast Contributors` only, the frame that the writer fills from
    /// the RSS credits. A `TPE1` value is not in it.
    #[test]
    fn adr_0080_task_019_contributors_reads_one_frame() {
        let result = TagCompareResult {
            path: String::new(),
            rows: Vec::new(),
            file_image: None,
            contributors: Vec::new(),
            value_routes: Vec::new(),
            id3_fields: vec![
                crate::audio_tags::Id3Field {
                    frame_id: "TPE1".into(),
                    value: "Strange Love".into(),
                },
                crate::audio_tags::Id3Field {
                    frame_id: "TXXX:Podcast Contributors".into(),
                    value: "bass: Josh Moroz".into(),
                },
            ],
            total_tracks: None,
            format: None,
        };
        assert_eq!(
            super::id3_value_for_field("Contributors", &result).as_deref(),
            Some("bass: Josh Moroz")
        );
        assert_eq!(
            super::id3_compare_value_for_field("Contributors", &result).as_deref(),
            Some("bass: Josh Moroz")
        );
    }
}

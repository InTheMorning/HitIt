//! Playlist RSS check action and report display (ADR 0076 Decision 2).
//!
//! This module projects the playlist RSS check actor snapshot into the
//! "Check RSS" action and the check report of the playlist page. The
//! report names the feed, the host and the HTTP status of each result. It
//! gives the recorded start and finish times of the run.
//!
//! ADR 0076 packet 002 adds the applied differences. Each difference names
//! the feed, the track, the field, the old value, the new value and the
//! check time. Each stale feed gets a podping.me link. The app sends no
//! podping.
//!
//! ADR 0076 packet 005 adds a "Copy feed URL" action beside each podping.me
//! link, and it names the requested wait of each host that the check
//! stopped after a `Retry-After` value.

#![warn(clippy::pedantic)]

use serde_json::Value;

use crate::localization::{self, label, message, Value as LocaleValue};
use crate::runtime::{
    wait_seconds, DifferenceKind, HostStopReason, PlaylistRssCheckSnapshot, PlaylistRssRun,
    RssCheckRunState, RssCheckTrigger, RssFeedCheck, RssFeedOutcome, RssField, StoppedHost,
    StoredDifference,
};
use crate::view_models::format::fmt_duration;
use musicindex_language::credit_roles::role_name;

/// The podping.me page. ADR 0075 Decision I and ADR 0076 Decision 4 direct
/// the operator there. The app sends no podping.
pub(crate) const PODPING_URL: &str = "https://podping.me/";

/// The longest value text that one difference row shows. The stored
/// difference row keeps the full value.
const VALUE_TEXT_LIMIT: usize = 160;

/// Typed availability of the "Check RSS" action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistRssCheckAvailability {
    Available,
    /// A check of this playlist runs.
    Running,
    /// The playlist has no track, so it has no feed to check.
    EmptyPlaylist,
    /// The background runtime is not available.
    RuntimeUnavailable,
}

/// Display contract of the "Check RSS" action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistCheckRssActionDisplay {
    pub(crate) button_id: String,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: &'static str,
    pub(crate) availability: PlaylistRssCheckAvailability,
    pub(crate) enabled: bool,
}

impl PlaylistCheckRssActionDisplay {
    #[must_use]
    pub(crate) fn new(playlist_id: i64, availability: PlaylistRssCheckAvailability) -> Self {
        let a11y_label = match availability {
            PlaylistRssCheckAvailability::Available => label("playlist-check-accessible"),
            PlaylistRssCheckAvailability::Running => label("playlist-check-running-accessible"),
            PlaylistRssCheckAvailability::EmptyPlaylist => label("playlist-check-empty-accessible"),
            PlaylistRssCheckAvailability::RuntimeUnavailable => {
                label("playlist-check-unavailable-accessible")
            }
        };
        Self {
            button_id: format!("playlist-check-rss-{playlist_id}"),
            label: label("playlist-check-action"),
            a11y_label,
            availability,
            enabled: availability == PlaylistRssCheckAvailability::Available,
        }
    }
}

/// Availability of the action from the playlist state and the snapshot.
#[must_use]
pub(crate) fn availability(
    playlist_id: i64,
    track_count: usize,
    snapshot: Option<&PlaylistRssCheckSnapshot>,
) -> PlaylistRssCheckAvailability {
    let Some(snapshot) = snapshot else {
        return PlaylistRssCheckAvailability::RuntimeUnavailable;
    };
    if snapshot.is_running(playlist_id) {
        PlaylistRssCheckAvailability::Running
    } else if track_count == 0 {
        PlaylistRssCheckAvailability::EmptyPlaylist
    } else {
        PlaylistRssCheckAvailability::Available
    }
}

/// Role of one feed row. The row text states the result, so the role is
/// never the only signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistRssFeedRowRole {
    Waiting,
    Document,
    NotModified,
    Failed,
    NotChecked,
}

/// One feed row of the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistRssFeedRowDisplay {
    pub(crate) id: String,
    pub(crate) feed: String,
    pub(crate) result: String,
    pub(crate) role: PlaylistRssFeedRowRole,
}

/// Typed availability of the download action of an added track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AddedTrackDownloadAvailability {
    Available,
    /// The track was deleted after the check.
    TrackMissing,
}

/// The existing download action on a `track_added` difference row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AddedTrackDownloadDisplay {
    pub(crate) button_id: String,
    pub(crate) track_id: Option<i64>,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: String,
    pub(crate) availability: AddedTrackDownloadAvailability,
    pub(crate) enabled: bool,
}

/// One applied difference of the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistRssDifferenceRowDisplay {
    pub(crate) id: String,
    /// The feed, and the track when the difference belongs to a track.
    pub(crate) subject: String,
    pub(crate) feed: String,
    pub(crate) track: Option<String>,
    pub(crate) field: &'static str,
    pub(crate) old_value: String,
    pub(crate) new_value: String,
    /// The change in words: the old value, the new value and what the app did.
    pub(crate) change: String,
    /// The recorded check time, in UTC.
    pub(crate) time: String,
    pub(crate) download: Option<AddedTrackDownloadDisplay>,
}

/// Typed availability of the "Copy feed URL" action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyFeedUrlAvailability {
    Available,
    /// The stored difference has no feed URL.
    NoFeedUrl,
}

/// The "Copy feed URL" action beside the podping.me link of a stale feed
/// (ADR 0076 packet 005). The renderer puts `feed_url` on the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CopyFeedUrlDisplay {
    pub(crate) button_id: String,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: String,
    pub(crate) availability: CopyFeedUrlAvailability,
    pub(crate) enabled: bool,
    /// The text that the action puts on the clipboard.
    pub(crate) feed_url: Option<String>,
}

/// The podping.me link of one stale feed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PodpingLinkDisplay {
    pub(crate) id: String,
    pub(crate) feed_id: i64,
    pub(crate) text: String,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: String,
    pub(crate) url: &'static str,
    pub(crate) copy_feed_url: CopyFeedUrlDisplay,
}

/// The report of the latest check of a playlist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistRssCheckReportDisplay {
    pub(crate) id: String,
    pub(crate) heading: &'static str,
    pub(crate) trigger: RssCheckTrigger,
    pub(crate) running: bool,
    pub(crate) summary: String,
    pub(crate) counts: Option<String>,
    pub(crate) rows: Vec<PlaylistRssFeedRowDisplay>,
    pub(crate) stopped_hosts: Vec<String>,
    pub(crate) error: Option<String>,
    /// One sentence that counts the applied differences, when the run has one.
    pub(crate) differences_summary: Option<String>,
    pub(crate) differences: Vec<PlaylistRssDifferenceRowDisplay>,
    pub(crate) podping_links: Vec<PodpingLinkDisplay>,
}

/// Build the report of the latest run, or `None` when the playlist has no run.
#[must_use]
pub(crate) fn report(
    playlist_id: i64,
    snapshot: Option<&PlaylistRssCheckSnapshot>,
) -> Option<PlaylistRssCheckReportDisplay> {
    let run = snapshot?.run(playlist_id)?;
    Some(PlaylistRssCheckReportDisplay {
        id: format!("playlist-rss-check-report-{playlist_id}"),
        heading: label("playlist-check-heading"),
        trigger: run.trigger,
        running: run.is_running(),
        summary: summary(run),
        counts: (!run.feeds.is_empty()).then(|| counts(run)),
        rows: run
            .feeds
            .iter()
            .map(|feed| row(playlist_id, feed))
            .collect(),
        stopped_hosts: run.stopped_hosts.iter().map(stopped_host).collect(),
        error: run.error.clone(),
        differences_summary: differences_summary(run),
        differences: run
            .differences
            .iter()
            .map(|difference| difference_row(playlist_id, difference))
            .collect(),
        podping_links: podping_links(playlist_id, run),
    })
}

/// Typed action of a playlist row of a removed track (ADR 0076 Decision 7,
/// operator decision 2026-09-24).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaylistRemovedTrackActionKind {
    /// Remove this one entry, at this position, from this playlist.
    RemoveFromPlaylist {
        /// The playlist of the row.
        playlist_id: i64,
        /// The position of the row in the playlist.
        position: i64,
    },
    /// Ask for confirmation, and then remove the track from each playlist
    /// that holds it.
    RemoveFromAllPlaylists {
        /// Local track database id.
        track_id: i64,
    },
}

/// Typed availability of a playlist row action of a removed track.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaylistRemovedTrackActionAvailability {
    /// The action can be run.
    Available,
}

impl PlaylistRemovedTrackActionAvailability {
    /// Returns whether a renderer should disable the control.
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        match self {
            Self::Available => false,
        }
    }
}

/// One action of a playlist row of a removed track.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistRemovedTrackActionDisplay {
    pub(crate) kind: PlaylistRemovedTrackActionKind,
    pub(crate) id: String,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: String,
    pub(crate) availability: PlaylistRemovedTrackActionAvailability,
}

/// The row error and the two actions of a playlist row of a track with an
/// unconfirmed "removed from feed" mark (ADR 0076 Decision 7).
///
/// The two actions are destructive. A row with only destructive buttons
/// cannot obey musicindex ADR 0064 R-ACT-8, so the row shows one button
/// "Remove…" that opens a menu with the two actions (musicindex ADR 0064
/// R-ACT-10).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistRemovedFromFeedDisplay {
    /// The row error, with the recorded UTC time of the check.
    pub(crate) error: String,
    /// The element id of the "Remove…" menu button.
    pub(crate) menu_id: String,
    /// The label of the menu button.
    pub(crate) menu_label: &'static str,
    /// The accessible name of the menu button.
    pub(crate) menu_a11y_label: String,
    pub(crate) remove_from_playlist: PlaylistRemovedTrackActionDisplay,
    pub(crate) remove_from_all_playlists: PlaylistRemovedTrackActionDisplay,
}

impl PlaylistRemovedFromFeedDisplay {
    /// The items of the "Remove…" menu, from top to bottom.
    #[must_use]
    pub(crate) const fn menu_items(&self) -> [&PlaylistRemovedTrackActionDisplay; 2] {
        [&self.remove_from_playlist, &self.remove_from_all_playlists]
    }
}

/// The row error and actions of a playlist row, when the track has a
/// "removed from feed" mark in the snapshot.
#[must_use]
pub(crate) fn removed_from_feed_row(
    snapshot: Option<&PlaylistRssCheckSnapshot>,
    playlist_id: i64,
    track_id: i64,
    position: i64,
    title: &str,
) -> Option<PlaylistRemovedFromFeedDisplay> {
    let at = snapshot?.removed_mark(playlist_id, track_id)?;
    Some(PlaylistRemovedFromFeedDisplay {
        error: message("playlist-removed-error", &[("time", time(at).into())]),
        menu_id: format!("playlist-removed-menu-{playlist_id}-{position}"),
        menu_label: label("item-release-track-remove"),
        menu_a11y_label: message(
            "playlist-removed-menu-accessible",
            &[("title", title.into())],
        ),
        remove_from_playlist: PlaylistRemovedTrackActionDisplay {
            kind: PlaylistRemovedTrackActionKind::RemoveFromPlaylist {
                playlist_id,
                position,
            },
            id: format!("playlist-removed-remove-{playlist_id}-{position}"),
            label: label("item-release-track-remove-playlist"),
            a11y_label: message(
                "item-playlist-track-remove-accessible",
                &[("title", title.into())],
            ),
            availability: PlaylistRemovedTrackActionAvailability::Available,
        },
        remove_from_all_playlists: PlaylistRemovedTrackActionDisplay {
            kind: PlaylistRemovedTrackActionKind::RemoveFromAllPlaylists { track_id },
            id: format!("playlist-removed-remove-all-{playlist_id}-{position}"),
            label: label("playlist-removed-all"),
            a11y_label: message(
                "playlist-removed-all-accessible",
                &[("title", title.into())],
            ),
            availability: PlaylistRemovedTrackActionAvailability::Available,
        },
    })
}

/// One sentence for a host that the check stopped. It names the host and
/// the requested wait when the response gave one.
fn stopped_host(stopped: &StoppedHost) -> String {
    let host = stopped.host.as_str();
    match stopped.reason {
        HostStopReason::TooManyRequests {
            requested_wait: None,
        } => message("playlist-check-host-throttled", &[("host", host.into())]),
        HostStopReason::TooManyRequests {
            requested_wait: Some(wait),
        } => message(
            "playlist-check-host-throttled-wait",
            &[("host", host.into()), ("seconds", wait_count(wait))],
        ),
        HostStopReason::RetryAfterLimit { requested_wait } => message(
            "playlist-check-host-wait-limit",
            &[
                ("host", host.into()),
                ("seconds", wait_count(requested_wait)),
                (
                    "limit",
                    wait_count(crate::runtime::playlist_rss_check::MAX_RETRY_AFTER),
                ),
            ],
        ),
    }
}

fn wait_count(wait: std::time::Duration) -> LocaleValue<'static> {
    let seconds = wait_seconds(wait);
    usize::try_from(seconds).map_or_else(|_| seconds.to_string().into(), Into::into)
}

fn differences_summary(run: &PlaylistRssRun) -> Option<String> {
    if run.differences.is_empty() {
        return None;
    }
    Some(message(
        "playlist-check-differences",
        &[
            ("count", run.differences.len().into()),
            ("feeds", stale_feeds(run).len().into()),
        ],
    ))
}

fn stale_feeds(run: &PlaylistRssRun) -> Vec<&StoredDifference> {
    let mut feeds: Vec<&StoredDifference> = Vec::new();
    for difference in &run.differences {
        if !feeds.iter().any(|feed| feed.feed_id == difference.feed_id) {
            feeds.push(difference);
        }
    }
    feeds
}

fn feed_name(id: i64, title: Option<&str>, url: Option<&str>) -> String {
    title
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .or(url)
        .map_or_else(
            || {
                message(
                    "playlist-check-feed-fallback",
                    &[("id", id.to_string().into())],
                )
            },
            str::to_owned,
        )
}

fn podping_links(playlist_id: i64, run: &PlaylistRssRun) -> Vec<PodpingLinkDisplay> {
    stale_feeds(run)
        .into_iter()
        .map(|difference| {
            let feed = feed_name(
                difference.feed_id,
                difference.feed_title.as_deref(),
                difference.feed_url.as_deref(),
            );
            let feed_url = difference
                .feed_url
                .as_deref()
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .map(str::to_owned);
            let availability = if feed_url.is_some() {
                CopyFeedUrlAvailability::Available
            } else {
                CopyFeedUrlAvailability::NoFeedUrl
            };
            let copy_feed_url = CopyFeedUrlDisplay {
                button_id: format!(
                    "playlist-rss-check-{playlist_id}-copy-feed-url-{}",
                    difference.feed_id
                ),
                label: label("playlist-copy-feed-url"),
                a11y_label: match availability {
                    CopyFeedUrlAvailability::Available => message(
                        "playlist-copy-feed-accessible",
                        &[("feed", feed.as_str().into())],
                    ),
                    CopyFeedUrlAvailability::NoFeedUrl => message(
                        "playlist-copy-feed-missing-accessible",
                        &[("feed", feed.as_str().into())],
                    ),
                },
                availability,
                enabled: availability == CopyFeedUrlAvailability::Available,
                feed_url,
            };
            PodpingLinkDisplay {
                id: format!(
                    "playlist-rss-check-{playlist_id}-podping-{}",
                    difference.feed_id
                ),
                feed_id: difference.feed_id,
                text: match difference.feed_url.as_deref() {
                    Some(address) => message(
                        "playlist-podping-with-address",
                        &[("feed", feed.as_str().into()), ("address", address.into())],
                    ),
                    None => message(
                        "playlist-podping-without-address",
                        &[("feed", feed.as_str().into())],
                    ),
                },
                label: label("playlist-podping-open"),
                a11y_label: message(
                    "playlist-podping-accessible",
                    &[("feed", feed.as_str().into())],
                ),
                url: PODPING_URL,
                copy_feed_url,
            }
        })
        .collect()
}

fn field_label(field: RssField) -> &'static str {
    match field {
        RssField::Title => label("item-feed-title-fact"),
        RssField::Description => label("item-metadata-description"),
        RssField::Artwork => label("playlist-check-field-artwork"),
        RssField::Link => label("playlist-check-field-link"),
        RssField::Enclosure => label("playlist-check-field-enclosure"),
        RssField::Duration => label("item-metadata-duration"),
        RssField::Date => label("playlist-check-field-date"),
        RssField::Explicit => label("item-metadata-explicit"),
        RssField::Language => label("item-metadata-language"),
        RssField::AlbumArtist => label("playlist-check-field-album-artist"),
        RssField::Artist => label("item-metadata-artist"),
        RssField::Owner => label("item-feed-owner"),
        RssField::Persons => label("playlist-check-field-persons"),
        RssField::Nostr => label("playlist-check-field-nostr"),
        RssField::PaymentRoutes => label("playlist-check-field-payment-routes"),
        // ADR 0085 Decision 1 permits the RSS element name.
        RssField::Publisher => label("playlist-check-field-publisher"),
        RssField::Track => label("library-row-kind-track"),
    }
}

fn shorten(text: String) -> String {
    if text.chars().count() <= VALUE_TEXT_LIMIT {
        return text;
    }
    let mut short = text.chars().take(VALUE_TEXT_LIMIT).collect::<String>();
    short.push('…');
    short
}

/// The operator text of one stored value.
fn value_text(field: RssField, value: Option<&Value>) -> String {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return label("playlist-check-no-value").to_owned();
    };
    let text = match (field, value) {
        (_, Value::String(text)) => text.trim().to_owned(),
        (_, Value::Bool(flag)) => if *flag {
            label("item-metadata-explicit-yes")
        } else {
            label("playlist-check-explicit-no")
        }
        .to_owned(),
        (RssField::Enclosure, value) => match (value["url"].as_str(), value["type"].as_str()) {
            (Some(url), Some(mime)) => message(
                "playlist-check-enclosure",
                &[("url", url.into()), ("mime", mime.into())],
            ),
            (Some(url), None) => url.to_owned(),
            (None, Some(mime)) => mime.to_owned(),
            (None, None) => label("playlist-check-no-value").to_owned(),
        },
        (RssField::Duration, value) => value["seconds"].as_i64().map_or_else(
            || {
                value["raw"]
                    .as_str()
                    .unwrap_or(label("playlist-check-no-value"))
                    .to_owned()
            },
            fmt_duration,
        ),
        (RssField::Date, value) => value["text"].as_str().map_or_else(
            || {
                value["instant"]
                    .as_i64()
                    .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
                    .map_or_else(
                        || label("playlist-check-no-value").to_owned(),
                        |at| at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                    )
            },
            str::to_owned,
        ),
        (RssField::Persons, Value::Array(persons)) => persons
            .iter()
            .map(|person| {
                let name = person["name"]
                    .as_str()
                    .unwrap_or(label("playlist-check-person-unnamed"));
                match person["role"].as_str() {
                    // Musicindex ADR 0162 R-LANG-10: only the shown name changes.
                    Some(role) => {
                        let role =
                            role_name(role, person["group"].as_str(), localization::language());
                        message(
                            "item-contributor-name-role",
                            &[("name", name.into()), ("role", role.into())],
                        )
                    }
                    None => name.to_owned(),
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
        (RssField::Nostr, Value::Array(ids)) => ids
            .iter()
            .filter_map(|id| id["value"].as_str())
            .collect::<Vec<_>>()
            .join(", "),
        (RssField::PaymentRoutes, value) => recipient_values(value),
        // ADR 0085 Decision 1 permits the RSS element name.
        (RssField::Publisher, value) => {
            match (value["feed_guid"].as_str(), value["feed_url"].as_str()) {
                (Some(guid), Some(url)) => message(
                    "playlist-check-publisher",
                    &[("guid", guid.into()), ("url", url.into())],
                ),
                (None, Some(url)) => {
                    message("playlist-check-publisher-no-guid", &[("url", url.into())])
                }
                (Some(guid), None) => {
                    message("playlist-check-publisher-no-url", &[("guid", guid.into())])
                }
                (None, None) => label("playlist-check-publisher-no-guid-or-url").to_owned(),
            }
        }
        (_, value) => value.to_string(),
    };
    shorten(text)
}

fn recipient_values(value: &Value) -> String {
    let recipients = value["children"]["valueRecipient"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let names = recipients
        .iter()
        .map(|recipient| {
            let attrs = &recipient["attrs"];
            let name = attrs["name"]
                .as_str()
                .unwrap_or(label("playlist-check-recipient-unnamed"));
            let split = attrs["split"].as_str().unwrap_or("?");
            message(
                "playlist-check-recipient",
                &[("name", name.into()), ("split", split.into())],
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    message(
        "playlist-check-recipients",
        &[("count", recipients.len().into()), ("names", names.into())],
    )
}

fn difference_row(
    playlist_id: i64,
    difference: &StoredDifference,
) -> PlaylistRssDifferenceRowDisplay {
    let feed = feed_name(
        difference.feed_id,
        difference.feed_title.as_deref(),
        difference.feed_url.as_deref(),
    );
    let track = difference.track_id.map(|track_id| {
        difference
            .track_title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map_or_else(
                || {
                    message(
                        "playlist-check-track-fallback",
                        &[("id", track_id.to_string().into())],
                    )
                },
                str::to_owned,
            )
    });
    let subject = match &track {
        Some(track) => message(
            "playlist-check-subject",
            &[
                ("feed", feed.as_str().into()),
                ("track", track.as_str().into()),
            ],
        ),
        None => feed.clone(),
    };
    let old_value = value_text(difference.field, difference.old_value.as_ref());
    let new_value = value_text(difference.field, difference.new_value.as_ref());
    let (field, change) = match difference.kind {
        DifferenceKind::Changed => (
            field_label(difference.field),
            message(
                "playlist-check-changed",
                &[
                    ("old", old_value.as_str().into()),
                    ("new", new_value.as_str().into()),
                ],
            ),
        ),
        DifferenceKind::Cleared => (
            field_label(difference.field),
            message(
                "playlist-check-cleared",
                &[("old", old_value.as_str().into())],
            ),
        ),
        DifferenceKind::TrackAdded => (
            label("playlist-check-track-added"),
            label("playlist-check-track-added-detail").to_owned(),
        ),
        DifferenceKind::TrackRemoved => (
            label("playlist-check-track-removed"),
            label("playlist-check-track-removed-detail").to_owned(),
        ),
        DifferenceKind::TrackReturned => (
            label("playlist-check-track-returned"),
            label("playlist-check-track-returned-detail").to_owned(),
        ),
    };
    let download = (difference.kind == DifferenceKind::TrackAdded)
        .then(|| added_track_download(playlist_id, difference, &subject));
    PlaylistRssDifferenceRowDisplay {
        id: format!(
            "playlist-rss-check-{playlist_id}-difference-{}",
            difference.id
        ),
        subject,
        feed,
        track,
        field,
        old_value,
        new_value,
        change,
        time: message(
            "playlist-check-difference-time",
            &[("time", time(difference.recorded_at_us).into())],
        ),
        download,
    }
}

fn added_track_download(
    playlist_id: i64,
    difference: &StoredDifference,
    subject: &str,
) -> AddedTrackDownloadDisplay {
    let availability = if difference.track_id.is_some() {
        AddedTrackDownloadAvailability::Available
    } else {
        AddedTrackDownloadAvailability::TrackMissing
    };
    AddedTrackDownloadDisplay {
        button_id: format!(
            "playlist-rss-check-{playlist_id}-download-{}",
            difference.id
        ),
        track_id: difference.track_id,
        label: label("item-track-download"),
        a11y_label: match availability {
            AddedTrackDownloadAvailability::Available => message(
                "playlist-check-download-added-accessible",
                &[("subject", subject.into())],
            ),
            AddedTrackDownloadAvailability::TrackMissing => {
                label("playlist-check-added-missing-accessible").to_owned()
            }
        },
        availability,
        enabled: availability == AddedTrackDownloadAvailability::Available,
    }
}

fn time(us: i64) -> String {
    chrono::DateTime::from_timestamp_micros(us).map_or_else(
        || label("playlist-check-time-unknown").to_owned(),
        |at| at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
    )
}

fn summary(run: &PlaylistRssRun) -> String {
    let at = time(run.started_at_us);
    let started = match run.trigger {
        RssCheckTrigger::Button => message("playlist-check-start-button", &[("time", at.into())]),
        RssCheckTrigger::PlaybackStart => {
            message("playlist-check-start-playback", &[("time", at.into())])
        }
        RssCheckTrigger::CueLoad => message("playlist-check-start-cue", &[("time", at.into())]),
        RssCheckTrigger::FeedUpdate => {
            message("playlist-check-start-feed-update", &[("time", at.into())])
        }
    };
    let total = run.feeds.len();
    let state = match run.state {
        RssCheckRunState::Running if total == 0 => label("playlist-check-reading").to_owned(),
        RssCheckRunState::Running => message(
            "playlist-check-progress",
            &[("done", run.completed().into()), ("total", total.into())],
        ),
        RssCheckRunState::Finished => match run.finished_at_us {
            Some(finished) => message(
                "playlist-check-finished-at",
                &[("time", time(finished).into()), ("total", total.into())],
            ),
            None => message("playlist-check-finished", &[("total", total.into())]),
        },
        RssCheckRunState::Interrupted => message(
            "playlist-check-interrupted",
            &[("done", run.completed().into()), ("total", total.into())],
        ),
        RssCheckRunState::Failed => label("playlist-check-failed").to_owned(),
    };
    format!("{started} {state}")
}

fn counts(run: &PlaylistRssRun) -> String {
    message(
        "playlist-check-counts",
        &[
            ("received", run.count(RssFeedOutcome::Document).into()),
            ("unchanged", run.count(RssFeedOutcome::NotModified).into()),
            ("failed", run.count(RssFeedOutcome::Failed).into()),
            ("unchecked", run.count(RssFeedOutcome::NotChecked).into()),
        ],
    )
}

fn result_values(feed: &RssFeedCheck) -> [(&'static str, LocaleValue<'_>); 4] {
    [
        (
            "hasHost",
            if feed.host.is_some() { "yes" } else { "no" }.into(),
        ),
        ("host", feed.host.as_deref().unwrap_or_default().into()),
        (
            "hasStatus",
            if feed.http_status.is_some() {
                "yes"
            } else {
                "no"
            }
            .into(),
        ),
        (
            "status",
            usize::from(feed.http_status.unwrap_or_default()).into(),
        ),
    ]
}

/// Add the stored English message to the result of a received response.
fn with_message(result: String, feed: &RssFeedCheck) -> String {
    match feed
        .message
        .as_deref()
        .map(str::trim)
        .filter(|message| !message.is_empty())
    {
        Some(note) => message(
            "playlist-check-response-with-note",
            &[("result", result.into()), ("note", note.into())],
        ),
        None => result,
    }
}

/// The name of a feed in the report: its title, its URL or its id.
fn check_feed_name(feed: &RssFeedCheck) -> String {
    feed_name(
        feed.feed_id,
        feed.title.as_deref(),
        feed.feed_url.as_deref(),
    )
}

/// The result text of a feed whose request failed.
fn failed_result(feed: &RssFeedCheck) -> String {
    match feed.message.as_deref() {
        Some(note) => message("playlist-check-failed-note", &[("note", note.into())]),
        None => message("playlist-check-failed-request", &result_values(feed)),
    }
}

/// The words of each failure of a run that ended: one text for each feed
/// that failed, and the error of a run that failed. The status bar event
/// list records them (ADR 0101 Decision 7). They are the words of the
/// report row, with the feed name before them.
#[must_use]
pub(crate) fn failure_words(run: &PlaylistRssRun) -> Vec<String> {
    let feeds = run
        .feeds
        .iter()
        .filter(|feed| feed.outcome == Some(RssFeedOutcome::Failed))
        .map(|feed| {
            message(
                "playlist-check-failure-event",
                &[
                    ("feed", check_feed_name(feed).into()),
                    ("result", failed_result(feed).into()),
                ],
            )
        });
    feeds.chain(run.error.clone()).collect()
}

fn row(playlist_id: i64, feed: &RssFeedCheck) -> PlaylistRssFeedRowDisplay {
    let name = check_feed_name(feed);
    let values = result_values(feed);
    let (role, result) = match feed.outcome {
        None => (
            PlaylistRssFeedRowRole::Waiting,
            message("playlist-check-waiting", &values),
        ),
        Some(RssFeedOutcome::Document) => (
            PlaylistRssFeedRowRole::Document,
            with_message(message("playlist-check-received", &values), feed),
        ),
        Some(RssFeedOutcome::NotModified) => (
            PlaylistRssFeedRowRole::NotModified,
            with_message(message("playlist-check-not-modified", &values), feed),
        ),
        Some(RssFeedOutcome::Failed) => (PlaylistRssFeedRowRole::Failed, failed_result(feed)),
        Some(RssFeedOutcome::NotChecked) => (
            PlaylistRssFeedRowRole::NotChecked,
            match feed.message.as_deref() {
                Some(note) if note.trim().is_empty() => note.to_owned(),
                Some(note) => message("playlist-check-not-checked-note", &[("note", note.into())]),
                None => label("playlist-check-not-checked").to_owned(),
            },
        ),
    };
    PlaylistRssFeedRowDisplay {
        id: format!("playlist-rss-check-{playlist_id}-feed-{}", feed.feed_id),
        feed: name,
        result,
        role,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rss_feed() -> RssFeedCheck {
        RssFeedCheck {
            feed_id: 1,
            title: None,
            feed_url: None,
            host: None,
            outcome: None,
            http_status: None,
            observation_id: None,
            message: None,
        }
    }

    #[test]
    fn adr_0162_rss_result_forms_show_host_status_and_stored_notes() {
        let mut feed = rss_feed();
        assert_eq!(row(1, &feed).feed, "Feed 1");
        assert_eq!(
            row(1, &feed).result,
            "Waiting for the request to the feed host."
        );
        feed.host = Some("rss.test".into());
        assert_eq!(row(1, &feed).result, "Waiting for the request to rss.test.");
        for (outcome, expected) in [
            (
                RssFeedOutcome::Document,
                [
                    "rss.test sent the RSS document. The app recorded it. HTTP 200.",
                    "rss.test sent the RSS document. The app recorded it.",
                    "the feed host sent the RSS document. The app recorded it. HTTP 200.",
                    "the feed host sent the RSS document. The app recorded it.",
                ],
            ),
            (
                RssFeedOutcome::NotModified,
                [
                    "rss.test reported no change since the last check. HTTP 200.",
                    "rss.test reported no change since the last check.",
                    "the feed host reported no change since the last check. HTTP 200.",
                    "the feed host reported no change since the last check.",
                ],
            ),
            (
                RssFeedOutcome::Failed,
                [
                    "Failed. The request to rss.test failed. HTTP 200.",
                    "Failed. The request to rss.test failed.",
                    "Failed. The request to the feed host failed. HTTP 200.",
                    "Failed. The request to the feed host failed.",
                ],
            ),
        ] {
            feed.outcome = Some(outcome);
            let inputs = [
                (Some("rss.test"), Some(200)),
                (Some("rss.test"), None),
                (None, Some(200)),
                (None, None),
            ];
            for ((host, status), expected) in inputs.into_iter().zip(expected) {
                feed.host = host.map(str::to_owned);
                feed.http_status = status;
                assert_eq!(row(1, &feed).result, expected);
            }
        }

        feed.host = Some("rss.test".into());
        feed.http_status = Some(200);
        feed.message = Some("The stored note stays as it is.".into());
        for (outcome, expected) in [
            (RssFeedOutcome::Document, "rss.test sent the RSS document. The app recorded it. HTTP 200. The stored note stays as it is."),
            (RssFeedOutcome::NotModified, "rss.test reported no change since the last check. HTTP 200. The stored note stays as it is."),
            (RssFeedOutcome::Failed, "Failed. The stored note stays as it is."),
            (RssFeedOutcome::NotChecked, "The stored note stays as it is."),
        ] {
            feed.outcome = Some(outcome);
            assert_eq!(row(1, &feed).result, expected);
        }
        feed.message = None;
        assert_eq!(row(1, &feed).result, "Not checked.");
    }

    fn rss_run() -> PlaylistRssRun {
        PlaylistRssRun {
            run_id: None,
            playlist_id: 1,
            trigger: RssCheckTrigger::Button,
            started_at_us: 0,
            finished_at_us: None,
            state: RssCheckRunState::Running,
            feeds: Vec::new(),
            stopped_hosts: Vec::new(),
            differences: Vec::new(),
            error: None,
        }
    }

    #[test]
    fn adr_0162_rss_run_summary_covers_states_triggers_and_counts() {
        let mut run = rss_run();
        for (trigger, expected) in [
            (RssCheckTrigger::Button, "The Check RSS button started this check at 1970-01-01 00:00:00 UTC. The app reads the feeds of the playlist."),
            (RssCheckTrigger::PlaybackStart, "Playback from this playlist started this check at 1970-01-01 00:00:00 UTC. The app reads the feeds of the playlist."),
            (RssCheckTrigger::CueLoad, "Loading this playlist into the Show cue started this check at 1970-01-01 00:00:00 UTC. The app reads the feeds of the playlist."),
            (RssCheckTrigger::FeedUpdate, "Check all feeds started this check at 1970-01-01 00:00:00 UTC. The app reads the feeds of the playlist."),
        ] {
            run.trigger = trigger;
            assert_eq!(summary(&run), expected);
        }
        run.trigger = RssCheckTrigger::Button;
        let start = "The Check RSS button started this check at 1970-01-01 00:00:00 UTC.";
        for (count, running, interrupted, finished, finished_at) in [
            (0, "The app reads the feeds of the playlist.",
                "The app stopped before the check had a result for each feed. 0 of 0 feeds have a result.",
                "The check finished with a result for each of 0 feeds.",
                "The check finished at 1970-01-01 00:00:01 UTC with a result for each of 0 feeds."),
            (1, "1 of 1 feed has a result. The check continues.",
                "The app stopped before the check had a result for each feed. 1 of 1 feed has a result.",
                "The check finished with a result for each of 1 feed.",
                "The check finished at 1970-01-01 00:00:01 UTC with a result for each of 1 feed."),
            (2, "2 of 2 feeds have a result. The check continues.",
                "The app stopped before the check had a result for each feed. 2 of 2 feeds have a result.",
                "The check finished with a result for each of 2 feeds.",
                "The check finished at 1970-01-01 00:00:01 UTC with a result for each of 2 feeds."),
        ] {
            run.feeds = vec![RssFeedCheck { outcome: Some(RssFeedOutcome::Document), ..rss_feed() }; count];
            run.state = RssCheckRunState::Running;
            assert_eq!(summary(&run), format!("{start} {running}"));
            run.state = RssCheckRunState::Interrupted;
            assert_eq!(summary(&run), format!("{start} {interrupted}"));
            run.state = RssCheckRunState::Finished;
            run.finished_at_us = None;
            assert_eq!(summary(&run), format!("{start} {finished}"));
            run.finished_at_us = Some(1_000_000);
            assert_eq!(summary(&run), format!("{start} {finished_at}"));
        }
        run.state = RssCheckRunState::Failed;
        assert_eq!(summary(&run), format!("{start} The check did not start."));
        run.state = RssCheckRunState::Running;
        run.feeds = vec![rss_feed(); 2];
        assert_eq!(
            summary(&run),
            format!("{start} 0 of 2 feeds have a result. The check continues.")
        );
    }

    #[test]
    fn adr_0162_rss_outcome_counts_use_the_full_report_message() {
        let mut run = rss_run();
        for (count, expected) in [
            (0, "Documents received: 0. Not modified: 0. Failed: 0. Not checked: 0."),
            (1, "Documents received: 1. Not modified: 1. Failed: 1. Not checked: 1."),
            (2, "Documents received: 2. Not modified: 2. Failed: 2. Not checked: 2."),
            (1_000, "Documents received: 1,000. Not modified: 1,000. Failed: 1,000. Not checked: 1,000."),
        ] {
            run.feeds = [
                RssFeedOutcome::Document,
                RssFeedOutcome::NotModified,
                RssFeedOutcome::Failed,
                RssFeedOutcome::NotChecked,
            ].into_iter().flat_map(|outcome| {
                vec![RssFeedCheck { outcome: Some(outcome), ..rss_feed() }; count]
            }).collect();
            assert_eq!(counts(&run), expected);
        }
    }

    #[test]
    fn adr_0162_rss_difference_counts_and_podping_address_have_complete_forms() {
        let mut run = rss_run();
        assert_eq!(differences_summary(&run), None);
        let difference = StoredDifference {
            id: 1,
            run_id: 1,
            feed_id: 1,
            feed_title: Some("Album".into()),
            feed_url: None,
            track_id: None,
            track_title: None,
            field: RssField::Title,
            kind: DifferenceKind::Changed,
            old_value: None,
            new_value: None,
            recorded_at_us: 0,
        };
        let evidence = "The app keeps each earlier value as evidence and writes no audio tag.";
        run.differences.push(difference.clone());
        assert_eq!(differences_summary(&run).unwrap(), format!("The check wrote 1 RSS value to the stored values. Music Index has older data for 1 feed. {evidence}"));
        assert_eq!(podping_links(1, &run)[0].text, "Music Index has older data for Album. Open podping.me and submit the feed address to ask Music Index to read the feed again. The app sends no podping.");
        run.differences[0].feed_url = Some("https://rss.test/feed.xml".into());
        assert_eq!(podping_links(1, &run)[0].text, "Music Index has older data for Album. Open podping.me and submit https://rss.test/feed.xml to ask Music Index to read the feed again. The app sends no podping.");
        run.differences.push(difference);
        assert_eq!(differences_summary(&run).unwrap(), format!("The check wrote 2 RSS values to the stored values. Music Index has older data for 1 feed. {evidence}"));
        run.differences[1].feed_id = 2;
        assert_eq!(differences_summary(&run).unwrap(), format!("The check wrote 2 RSS values to the stored values. Music Index has older data for 2 feeds. {evidence}"));
    }

    #[test]
    fn adr_0162_rss_difference_rows_show_the_complete_change() {
        let mut difference = StoredDifference {
            id: 1,
            run_id: 1,
            feed_id: 1,
            feed_title: None,
            feed_url: None,
            track_id: Some(2),
            track_title: None,
            field: RssField::Title,
            kind: DifferenceKind::Changed,
            old_value: Some(Value::from("Old title")),
            new_value: Some(Value::from("New title")),
            recorded_at_us: 0,
        };
        for (kind, field, change) in [
            (DifferenceKind::Changed, "Title", "Old value: Old title. New value from RSS: New title. The app wrote the new value."),
            (DifferenceKind::Cleared, "Title", "Old value: Old title. RSS no longer states this value, so the app cleared it."),
            (DifferenceKind::TrackAdded, "Track added", "RSS lists a new track. The app stored it without a file. Use Download to get the file."),
            (DifferenceKind::TrackRemoved, "Track removed", "RSS no longer lists this track. The app marked it \"removed from feed\". The track, its file and its playlist entries stay."),
            (DifferenceKind::TrackReturned, "Track returned", "RSS lists this track again. The app cleared its \"removed from feed\" mark."),
        ] {
            difference.kind = kind;
            let row = difference_row(1, &difference);
            assert_eq!(row.field, field);
            assert_eq!(row.change, change);
            assert_eq!(row.subject, "Feed 1: Track 2");
            assert_eq!(row.time, "Checked at 1970-01-01 00:00:00 UTC.");
        }
        difference.kind = DifferenceKind::TrackAdded;
        let added = difference_row(1, &difference).download.unwrap();
        assert_eq!(added.a11y_label, "Download the added track Feed 1: Track 2");
        difference.track_id = None;
        let added = difference_row(1, &difference).download.unwrap();
        assert_eq!(
            added.a11y_label,
            "The added track is no longer stored, so the app cannot download it"
        );
    }

    #[test]
    fn adr_0162_rss_values_show_complete_recipient_and_publisher_forms() {
        let recipient = serde_json::json!({"attrs": {"name": "Rae", "split": "50"}});
        for (count, expected) in [
            (0, "0 recipients: "),
            (1, "1 recipient: Rae 50"),
            (2, "2 recipients: Rae 50, Rae 50"),
        ] {
            let value =
                serde_json::json!({"children": {"valueRecipient": vec![recipient.clone(); count]}});
            assert_eq!(value_text(RssField::PaymentRoutes, Some(&value)), expected);
        }
        for (guid, url, expected) in [
            (
                Some("guid"),
                Some("https://rss.test"),
                "podcast:publisher feed guid at https://rss.test",
            ),
            (
                None,
                Some("https://rss.test"),
                "podcast:publisher feed with no GUID at https://rss.test",
            ),
            (Some("guid"), None, "podcast:publisher feed guid"),
            (None, None, "podcast:publisher feed with no GUID"),
        ] {
            let value = serde_json::json!({"feed_guid": guid, "feed_url": url});
            assert_eq!(value_text(RssField::Publisher, Some(&value)), expected);
        }
        let enclosure = serde_json::json!({"url": "https://rss.test/file", "type": "audio/mpeg"});
        assert_eq!(
            value_text(RssField::Enclosure, Some(&enclosure)),
            "https://rss.test/file (audio/mpeg)"
        );
        let persons = serde_json::json!([{"name": "Rae", "role": "host"}, {}]);
        assert_eq!(
            value_text(RssField::Persons, Some(&persons)),
            "Rae (Host), A person without a name"
        );
    }

    #[test]
    fn adr_0162_rss_host_waits_show_complete_messages() {
        use std::time::Duration;

        for (seconds, sentence) in [
            (None, "The check stopped requests to rss.test after HTTP 429 (Too Many Requests)."),
            (Some(0), "The check stopped requests to rss.test after HTTP 429 (Too Many Requests). rss.test requested a wait of 0 seconds."),
            (Some(1), "The check stopped requests to rss.test after HTTP 429 (Too Many Requests). rss.test requested a wait of 1 second."),
            (Some(2), "The check stopped requests to rss.test after HTTP 429 (Too Many Requests). rss.test requested a wait of 2 seconds."),
        ] {
            let stopped = StoppedHost {
                host: "rss.test".into(),
                reason: HostStopReason::TooManyRequests { requested_wait: seconds.map(Duration::from_secs) },
            };
            assert_eq!(stopped_host(&stopped), sentence);
        }
        let stopped = StoppedHost {
            host: "rss.test".into(),
            reason: HostStopReason::RetryAfterLimit {
                requested_wait: Duration::from_secs(1_000),
            },
        };
        assert_eq!(stopped_host(&stopped), "The check stopped requests to rss.test. rss.test requested a wait of 1,000 seconds (Retry-After), and the limit is 60 seconds.");
    }

    /// M2a (ADR 0101 task 008): a failed feed gives the words of the report
    /// row, and a run error gives its own words. A feed with a result gives
    /// no event.
    #[test]
    fn adr_0101_task_008_failed_feed_gives_the_words_of_the_report_row() {
        let feed = |feed_id, outcome, message: Option<&str>| RssFeedCheck {
            feed_id,
            title: Some(format!("Feed title {feed_id}")),
            feed_url: None,
            host: Some("relay.test".to_owned()),
            outcome: Some(outcome),
            http_status: None,
            observation_id: None,
            message: message.map(str::to_owned),
        };
        let run = PlaylistRssRun {
            run_id: None,
            playlist_id: 1,
            trigger: RssCheckTrigger::Button,
            started_at_us: 0,
            finished_at_us: Some(1),
            state: RssCheckRunState::Finished,
            feeds: vec![
                feed(1, RssFeedOutcome::Document, None),
                feed(2, RssFeedOutcome::Failed, None),
                feed(3, RssFeedOutcome::Failed, Some("The host sent no file.")),
            ],
            stopped_hosts: Vec::new(),
            differences: Vec::new(),
            error: Some("The check could not read the playlist.".to_owned()),
        };
        assert_eq!(
            failure_words(&run),
            vec![
                "Feed title 2: Failed. The request to relay.test failed.".to_owned(),
                "Feed title 3: Failed. The host sent no file.".to_owned(),
                "The check could not read the playlist.".to_owned(),
            ]
        );
    }

    /// R2-16: the report exposes each difference with the feed, field, old
    /// value, new value, time and podping.me link.
    #[test]
    fn adr_0076_rss_comparison_report_exposes_differences_and_podping_link() {
        use crate::runtime::playlist_rss_check::test_support::snapshot_with_differences;
        let difference = |id: i64,
                          track_id: Option<i64>,
                          field,
                          kind,
                          old: Option<Value>,
                          new: Option<Value>| {
            StoredDifference {
                id,
                run_id: 1,
                feed_id: 7,
                feed_title: Some("Album".into()),
                feed_url: Some("https://feed.test/album.xml".into()),
                track_id,
                track_title: track_id.map(|_| "Song".to_owned()),
                field,
                kind,
                old_value: old,
                new_value: new,
                recorded_at_us: 1_790_000_000_000_000,
            }
        };
        let snapshot = snapshot_with_differences(
            3,
            vec![
                difference(
                    1,
                    None,
                    RssField::Title,
                    DifferenceKind::Changed,
                    Some(Value::from("Old album")),
                    Some(Value::from("New album")),
                ),
                difference(
                    2,
                    Some(9),
                    RssField::Track,
                    DifferenceKind::TrackAdded,
                    None,
                    Some(Value::from("Song")),
                ),
            ],
            &[(11, 1_790_000_000_000_000)],
        );
        let report = report(3, Some(&snapshot)).unwrap();
        assert_eq!(report.differences.len(), 2);
        let title = &report.differences[0];
        assert_eq!(title.feed, "Album");
        assert_eq!(title.track, None);
        assert_eq!(title.field, "Title");
        assert_eq!(title.old_value, "Old album");
        assert_eq!(title.new_value, "New album");
        assert!(title.change.contains("Old value: Old album."));
        assert!(title.change.contains("New value from RSS: New album."));
        assert_eq!(title.time, "Checked at 2026-09-21 14:13:20 UTC.");
        assert!(title.download.is_none());
        let added = &report.differences[1];
        assert_eq!(added.subject, "Album: Song");
        let download = added.download.as_ref().unwrap();
        assert!(download.enabled);
        assert_eq!(download.track_id, Some(9));
        assert_eq!(report.podping_links.len(), 1);
        let link = &report.podping_links[0];
        assert_eq!(link.url, "https://podping.me/");
        assert_eq!(link.feed_id, 7);
        assert!(link.text.contains("https://feed.test/album.xml"));
        assert!(link.text.contains("The app sends no podping."));
        assert!(report
            .differences_summary
            .as_deref()
            .is_some_and(|summary| summary.contains("2 RSS values")));
        assert!(removed_from_feed_row(Some(&snapshot), 3, 11, 0, "Song")
            .is_some_and(|row| row.error.starts_with("Removed from feed on 2026-09-21 ")));
        assert_eq!(
            removed_from_feed_row(Some(&snapshot), 3, 12, 1, "Song"),
            None
        );
    }

    /// ADR 0085 Decision 1: the report names the `podcast:publisher`
    /// element, never the word "Publisher" alone.
    #[test]
    fn adr_0085_feed_page_rss_check_report_names_the_podcast_publisher_element() {
        use crate::runtime::playlist_rss_check::test_support::snapshot_with_differences;
        let old = serde_json::json!({
            "feed_guid": "old-guid",
            "feed_url": "https://old.test/feed.xml"
        });
        let new = serde_json::json!({
            "feed_guid": "new-guid",
            "feed_url": "https://new.test/feed.xml"
        });
        let difference = StoredDifference {
            id: 1,
            run_id: 1,
            feed_id: 7,
            feed_title: Some("Album".into()),
            feed_url: Some("https://feed.test/album.xml".into()),
            track_id: None,
            track_title: None,
            field: RssField::Publisher,
            kind: DifferenceKind::Changed,
            old_value: Some(old),
            new_value: Some(new),
            recorded_at_us: 1_790_000_000_000_000,
        };
        let snapshot = snapshot_with_differences(3, vec![difference], &[]);

        let report = report(3, Some(&snapshot)).unwrap();

        let row = &report.differences[0];
        assert_eq!(row.field, "podcast:publisher");
        assert_eq!(
            row.old_value,
            "podcast:publisher feed old-guid at https://old.test/feed.xml"
        );
        assert_eq!(
            row.new_value,
            "podcast:publisher feed new-guid at https://new.test/feed.xml"
        );
        for text in [row.field, row.old_value.as_str(), row.new_value.as_str()] {
            assert!(
                !text.to_lowercase().contains("publisher")
                    || text.to_lowercase().contains("podcast:publisher"),
                "the word \"publisher\" must appear only as the RSS element name: {text}"
            );
        }
    }

    #[test]
    fn adr_0076_playlist_check_availability_follows_run_and_tracks() {
        let snapshot = PlaylistRssCheckSnapshot::default();
        assert_eq!(
            availability(1, 3, Some(&snapshot)),
            PlaylistRssCheckAvailability::Available
        );
        assert_eq!(
            availability(1, 0, Some(&snapshot)),
            PlaylistRssCheckAvailability::EmptyPlaylist
        );
        assert_eq!(
            availability(1, 3, None),
            PlaylistRssCheckAvailability::RuntimeUnavailable
        );
        let action = PlaylistCheckRssActionDisplay::new(1, PlaylistRssCheckAvailability::Running);
        assert!(!action.enabled);
        assert_eq!(action.label, "Check RSS");
    }

    /// R3-13: a playlist row of a removed track exposes the row error and
    /// the two typed playlist actions with accessibility labels.
    #[test]
    fn adr_0131_remove_from_all_playlists_label() {
        use crate::runtime::playlist_rss_check::test_support::snapshot_with_differences;

        // 2026-09-24 10:00:00 UTC, the recorded time of a check.
        let snapshot = snapshot_with_differences(3, Vec::new(), &[(11, 1_790_244_000_000_000)]);
        let row = removed_from_feed_row(Some(&snapshot), 3, 11, 4, "Gone Song").unwrap();
        assert_eq!(
            row.error,
            "Removed from feed on 2026-09-24 10:00:00 UTC. Remove it from the playlist, or confirm it in the readiness list."
        );
        assert_eq!(
            row.remove_from_playlist.kind,
            PlaylistRemovedTrackActionKind::RemoveFromPlaylist {
                playlist_id: 3,
                position: 4
            }
        );
        assert_eq!(row.remove_from_playlist.label, "Remove from Playlist");
        assert_eq!(
            row.remove_from_playlist.a11y_label,
            "Remove Gone Song from this playlist"
        );
        assert!(!row.remove_from_playlist.availability.disabled());
        assert_eq!(
            row.remove_from_all_playlists.kind,
            PlaylistRemovedTrackActionKind::RemoveFromAllPlaylists { track_id: 11 }
        );
        assert_eq!(
            row.remove_from_all_playlists.label,
            "Remove from All Playlists"
        );
        assert_eq!(
            row.remove_from_all_playlists.a11y_label,
            "Remove Gone Song from all playlists"
        );
        assert_ne!(
            row.remove_from_playlist.id,
            row.remove_from_all_playlists.id
        );
        assert_eq!(
            removed_from_feed_row(Some(&snapshot), 3, 12, 5, "Other"),
            None
        );
        assert_eq!(removed_from_feed_row(None, 3, 11, 4, "Gone Song"), None);
    }

    /// musicindex ADR 0064 R-ACT-10: the row
    /// of a removed track shows one button "Remove…". Its menu lists
    /// "Remove from playlist", then "Remove from all playlists" (ADR 0020
    /// R-ACT-3 item 2).
    #[test]
    fn adr_0064_removed_track_row_shows_one_remove_menu() {
        use crate::runtime::playlist_rss_check::test_support::snapshot_with_differences;

        let snapshot = snapshot_with_differences(3, Vec::new(), &[(11, 1_790_244_000_000_000)]);
        let row = removed_from_feed_row(Some(&snapshot), 3, 11, 4, "Gone Song").unwrap();
        assert_eq!(
            row.menu_label, "Remove…",
            "musicindex ADR 0064 R-ACT-10: the removed track row shows one button \"Remove…\" that opens a menu. Do not show the two destructive actions as buttons."
        );
        let kinds = row.menu_items().map(|item| item.kind);
        assert_eq!(
            kinds,
            [
                PlaylistRemovedTrackActionKind::RemoveFromPlaylist {
                    playlist_id: 3,
                    position: 4
                },
                PlaylistRemovedTrackActionKind::RemoveFromAllPlaylists { track_id: 11 },
            ],
            "musicindex ADR 0064 R-ACT-10: the menu lists \"Remove from Playlist\", then \"Remove from All Playlists\"."
        );
        assert_ne!(row.menu_id, row.remove_from_playlist.id);
        assert!(row.menu_a11y_label.contains("Gone Song"));
    }

    /// R5-03: the report exposes "Copy feed URL" for each stale feed, with
    /// typed availability and an accessibility label. The action carries
    /// the feed URL.
    #[test]
    fn adr_0076_follow_up_report_exposes_copy_feed_url_for_each_stale_feed() {
        use crate::runtime::playlist_rss_check::test_support::snapshot_with_differences;
        let difference = |id: i64, feed_id: i64, feed_url: Option<&str>| StoredDifference {
            id,
            run_id: 1,
            feed_id,
            feed_title: Some(format!("Album {feed_id}")),
            feed_url: feed_url.map(str::to_owned),
            track_id: None,
            track_title: None,
            field: RssField::Title,
            kind: DifferenceKind::Changed,
            old_value: Some(Value::from("Old")),
            new_value: Some(Value::from("New")),
            recorded_at_us: 1_790_000_000_000_000,
        };
        let snapshot = snapshot_with_differences(
            3,
            vec![
                difference(1, 7, Some("https://feed.test/seven.xml")),
                difference(2, 7, Some("https://feed.test/seven.xml")),
                difference(3, 8, Some("https://feed.test/eight.xml")),
                difference(4, 9, None),
            ],
            &[],
        );
        let display = report(3, Some(&snapshot)).unwrap();
        assert_eq!(display.podping_links.len(), 3);
        let seven = &display.podping_links[0].copy_feed_url;
        assert_eq!(seven.label, "Copy feed URL");
        assert_eq!(seven.availability, CopyFeedUrlAvailability::Available);
        assert!(seven.enabled);
        assert_eq!(
            seven.feed_url.as_deref(),
            Some("https://feed.test/seven.xml")
        );
        assert_eq!(
            seven.a11y_label,
            "Copy the feed URL of Album 7 to the clipboard"
        );
        let eight = &display.podping_links[1].copy_feed_url;
        assert_eq!(
            eight.feed_url.as_deref(),
            Some("https://feed.test/eight.xml")
        );
        assert_ne!(seven.button_id, eight.button_id);
        let missing = &display.podping_links[2].copy_feed_url;
        assert_eq!(missing.availability, CopyFeedUrlAvailability::NoFeedUrl);
        assert!(!missing.enabled);
        assert_eq!(missing.feed_url, None);
        assert!(!missing.a11y_label.is_empty());
        assert_eq!(display.podping_links[0].url, PODPING_URL);
    }

    /// R5-02, report side: the report names the stopped host and the
    /// requested wait.
    #[test]
    fn adr_0076_follow_up_report_names_host_and_requested_wait() {
        use crate::runtime::playlist_rss_check::test_support::snapshot_with_stopped_host;
        use crate::runtime::StoppedHost;
        use std::time::Duration;
        let snapshot = snapshot_with_stopped_host(
            3,
            StoppedHost {
                host: "limited.test".to_owned(),
                reason: HostStopReason::RetryAfterLimit {
                    requested_wait: Duration::from_secs(61),
                },
            },
        );
        let limited = report(3, Some(&snapshot)).unwrap();
        assert_eq!(
            limited.stopped_hosts,
            ["The check stopped requests to limited.test. limited.test requested a wait of 61 seconds (Retry-After), and the limit is 60 seconds."]
        );
        let snapshot = snapshot_with_stopped_host(
            3,
            StoppedHost {
                host: "busy.test".to_owned(),
                reason: HostStopReason::TooManyRequests {
                    requested_wait: Some(Duration::from_millis(300_500)),
                },
            },
        );
        let busy = report(3, Some(&snapshot)).unwrap();
        assert_eq!(
            busy.stopped_hosts,
            ["The check stopped requests to busy.test after HTTP 429 (Too Many Requests). busy.test requested a wait of 301 seconds."]
        );
    }
}

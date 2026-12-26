//! Shared entity-detail projections.
//!
//! This module formats source-normalized [`crate::views`] facts into plain
//! display data. Screens bind the resulting values to GPUI controls elsewhere.

#![warn(clippy::pedantic)]

pub(crate) const MUSICINDEX_NOT_IN_INDEX_ID: &str = "Not in the index yet";

pub(crate) fn musicindex_not_in_index_label() -> &'static str {
    label("item-identity-index-unavailable")
}

use crate::localization::{self, label, message};
use std::collections::BTreeMap;

use crate::view_models::album_page::{AlbumNameLinkTarget, AlbumNameLinkVm};
use crate::view_models::format::{fmt_date, fmt_runtime};
use crate::view_models::named_feeds::{artist_pages, ArtistPage, ArtistPageKind, NamedFeed};
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::role_words::{
    capitalize_first, credit_role_name, known_roles, role_list_text, stated_sides_text,
};
use crate::view_models::{ActionStatusMessageDisplay, ActionStatusMessageWidth};
use crate::views::{
    ArtistRef, ArtworkRef, ContributorView, EntityIdentityLinks, FeedRef, FeedView, FundingLink,
    TrackRef, TrackView,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntitySurfaceKind {
    Artist,
    /// A release page. ADR 0084 Decision 5: the curator sees "release" in
    /// place of "album" and "feed".
    Release,
    Track,
    Contributor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntitySurfaceContext {
    Discover,
    Library,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EntityActionKind {
    Download,
    Remove,
    AddToPlaylist,
    CompareMetadata,
    OpenMusicBrainz,
    OpenWebsite,
    OpenFunding,
    CopyNostr,
    OpenRss,
    OpenMusicIndex,
    MusicIndexUnavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EntityActionTarget {
    Artist(ArtistRef),
    Feed(FeedRef),
    Track(TrackRef),
    Contributor(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntityActionTone {
    Primary,
    Secondary,
    Quiet,
    DestructiveQuiet,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityActionDisplayKind {
    Website,
    Funding,
    Nostr,
    Rss,
    MusicIndex,
    MusicIndexUnavailable,
}

impl IdentityActionDisplayKind {
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Website => "website",
            Self::Funding => "funding",
            Self::Nostr => "nostr",
            Self::Rss => "rss",
            Self::MusicIndex => "musicindex",
            Self::MusicIndexUnavailable => "musicindex-unavailable",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdentityActionDisplay {
    pub id: String,
    pub kind: IdentityActionDisplayKind,
    pub payload: String,
    pub a11y_label: String,
    pub label: String,
    pub tooltip: Option<String>,
}

impl IdentityActionDisplayKind {
    /// Default screen-reader label for an identity action when the
    /// view-model has no payload-specific text. Mirrors
    /// `IdentityActionKind::default_a11y_label` on the composite side.
    #[must_use]
    pub fn default_a11y_label(self) -> &'static str {
        match self {
            Self::Website => label("item-identity-open-website-accessible"),
            Self::Funding => label("item-identity-open-funding-accessible"),
            Self::Nostr => label("item-identity-copy-nostr-accessible"),
            Self::Rss => label("item-identity-open-rss-accessible"),
            Self::MusicIndex | Self::MusicIndexUnavailable => label("item-identity-open-index"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackMembershipState {
    RemoteOnly,
    /// A download job of the track waits in the queue (orchestrator
    /// correction of 2026-10-20).
    Queued,
    /// A download job of the track runs.
    Downloading,
    InLibrary,
    Removing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleaseMembershipState {
    RemoteOnly,
    /// A download job of the release waits in the queue, and no job of
    /// the release runs (orchestrator correction of 2026-10-20).
    Queued,
    /// A download job of the release runs.
    Downloading,
    InLibrary,
    Removing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetadataPanelState {
    Hidden,
    Loading,
    Loaded,
    Empty,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrackActionState {
    pub membership: TrackMembershipState,
    pub download_available: bool,
}

impl TrackActionState {
    #[must_use]
    pub const fn new(membership: TrackMembershipState) -> Self {
        Self {
            membership,
            download_available: true,
        }
    }

    #[must_use]
    pub const fn with_download_available(mut self, is_available: bool) -> Self {
        self.download_available = is_available;
        self
    }

    #[must_use]
    pub fn primary_action(&self, target: EntityActionTarget) -> EntityActionVm {
        let action = match self.membership {
            TrackMembershipState::RemoteOnly => EntityActionVm::new(
                EntityActionKind::Download,
                target,
                label("item-track-download"),
                EntityActionTone::Secondary,
            ),
            TrackMembershipState::Queued => EntityActionVm::new(
                EntityActionKind::Download,
                target,
                label("library-download-queued"),
                EntityActionTone::Secondary,
            )
            .disabled(),
            TrackMembershipState::Downloading => EntityActionVm::new(
                EntityActionKind::Download,
                target,
                label("library-track-downloading"),
                EntityActionTone::Secondary,
            )
            .disabled(),
            TrackMembershipState::InLibrary => EntityActionVm::new(
                EntityActionKind::Remove,
                target,
                label("item-track-remove"),
                EntityActionTone::DestructiveQuiet,
            ),
            TrackMembershipState::Removing => EntityActionVm::new(
                EntityActionKind::Remove,
                target,
                label("library-track-removing"),
                EntityActionTone::DestructiveQuiet,
            )
            .disabled(),
        };

        if self.membership == TrackMembershipState::RemoteOnly && !self.download_available {
            action.disabled()
        } else {
            action
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrackMetadataActionState {
    pub context: EntitySurfaceContext,
    pub compare: MetadataPanelState,
    pub musicbrainz: MetadataPanelState,
    pub has_local_file: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedId3EditsDisplay {
    pub action_row_a11y_label: &'static str,
    pub message: ActionStatusMessageDisplay,
    pub apply_label: String,
    pub apply_enabled: bool,
    /// `true` while the apply runs. The button shows the spinner and the
    /// busy label (ADR 0101 Decision 12).
    pub apply_busy: bool,
    pub conflict_message: Option<ActionStatusMessageDisplay>,
    pub discard_label: &'static str,
    pub show_discard: bool,
}

impl StagedId3EditsDisplay {
    /// The buttons of the staged edit row from left to right. "Discard
    /// staged" removes the edits with no undo. It is the leftmost button,
    /// and a larger space follows it (musicindex ADR 0064 R-ACT-8).
    pub const ROW_ORDER: [StagedId3EditAction; 2] =
        [StagedId3EditAction::Discard, StagedId3EditAction::Apply];
}

/// One button of the staged edit row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StagedId3EditAction {
    /// "Discard staged".
    Discard,
    /// "Apply tags (N)". It is the usual action of the row.
    Apply,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MetadataFileActionsDisplay {
    pub reread_label: &'static str,
    pub redownload_label: &'static str,
}

impl TrackMetadataActionState {
    #[must_use]
    pub const fn new(
        context: EntitySurfaceContext,
        compare: MetadataPanelState,
        musicbrainz: MetadataPanelState,
        has_local_file: bool,
    ) -> Self {
        Self {
            context,
            compare,
            musicbrainz,
            has_local_file,
        }
    }

    #[must_use]
    pub const fn show_compare_panel(&self) -> bool {
        !matches!(self.compare, MetadataPanelState::Hidden)
    }

    #[must_use]
    pub const fn show_musicbrainz_panel(&self) -> bool {
        !matches!(self.musicbrainz, MetadataPanelState::Hidden)
    }

    #[must_use]
    pub fn compare_panel_loading_message() -> &'static str {
        label("item-metadata-reading-embedded")
    }

    #[must_use]
    pub fn musicbrainz_panel_loading_message() -> &'static str {
        label("item-musicbrainz-searching")
    }

    #[must_use]
    pub fn file_actions_display() -> MetadataFileActionsDisplay {
        MetadataFileActionsDisplay {
            reread_label: label("item-metadata-reread"),
            redownload_label: label("item-metadata-redownload"),
        }
    }

    #[must_use]
    pub fn duplicate_id3_target_message(conflicts: &[String]) -> String {
        message(
            "item-metadata-resolve-duplicate-target",
            &[
                ("count", conflicts.len().into()),
                ("targets", conflicts.join("; ").into()),
            ],
        )
    }

    #[must_use]
    pub fn id3_apply_error_message(error: impl std::fmt::Display) -> String {
        message(
            "item-metadata-apply-failed",
            &[("error", error.to_string().into())],
        )
    }

    #[must_use]
    pub fn compare_action(&self, target: EntityActionTarget) -> Option<EntityActionVm> {
        if self.context != EntitySurfaceContext::Library {
            return None;
        }

        if !self.has_local_file {
            return Some(
                EntityActionVm::new(
                    EntityActionKind::CompareMetadata,
                    target.clone(),
                    label("item-metadata-compare-id3"),
                    EntityActionTone::Quiet,
                )
                .disabled(),
            );
        }

        let action = match self.compare {
            MetadataPanelState::Loaded => EntityActionVm::new(
                EntityActionKind::CompareMetadata,
                target,
                label("item-metadata-hide-compare"),
                EntityActionTone::Quiet,
            ),
            MetadataPanelState::Loading => EntityActionVm::new(
                EntityActionKind::CompareMetadata,
                target,
                label("item-metadata-reading-id3"),
                EntityActionTone::Quiet,
            )
            .disabled(),
            MetadataPanelState::Empty | MetadataPanelState::Hidden => EntityActionVm::new(
                EntityActionKind::CompareMetadata,
                target,
                label("item-metadata-compare-id3"),
                EntityActionTone::Quiet,
            ),
        };
        Some(action)
    }

    #[must_use]
    pub fn musicbrainz_action(&self, target: EntityActionTarget) -> Option<EntityActionVm> {
        if self.context != EntitySurfaceContext::Library {
            return None;
        }

        if !self.has_local_file {
            return Some(
                EntityActionVm::new(
                    EntityActionKind::OpenMusicBrainz,
                    target,
                    label("item-musicbrainz-action"),
                    EntityActionTone::Quiet,
                )
                .disabled(),
            );
        }

        let action = match self.musicbrainz {
            MetadataPanelState::Loaded => EntityActionVm::new(
                EntityActionKind::OpenMusicBrainz,
                target,
                label("item-musicbrainz-hide"),
                EntityActionTone::Quiet,
            ),
            MetadataPanelState::Loading => EntityActionVm::new(
                EntityActionKind::OpenMusicBrainz,
                target,
                Self::musicbrainz_panel_loading_message(),
                EntityActionTone::Quiet,
            )
            .disabled(),
            MetadataPanelState::Empty | MetadataPanelState::Hidden => EntityActionVm::new(
                EntityActionKind::OpenMusicBrainz,
                target,
                label("item-musicbrainz-action"),
                EntityActionTone::Quiet,
            ),
        };
        Some(action)
    }

    #[must_use]
    pub fn actions(&self, target: EntityActionTarget) -> Vec<EntityActionVm> {
        let mut actions = Vec::new();
        if let Some(action) = self.compare_action(target.clone()) {
            actions.push(action);
        }
        if let Some(action) = self.musicbrainz_action(target) {
            actions.push(action);
        }
        actions
    }

    #[must_use]
    pub fn staged_id3_edits_display(
        &self,
        count: usize,
        applying: bool,
        conflict_text: Option<&str>,
    ) -> Option<StagedId3EditsDisplay> {
        if self.context != EntitySurfaceContext::Library || (count == 0 && !applying) {
            return None;
        }

        let has_conflicts = conflict_text.is_some_and(|text| !text.trim().is_empty());
        Some(StagedId3EditsDisplay {
            action_row_a11y_label: label("item-metadata-edit-actions-accessible"),
            message: ActionStatusMessageDisplay::neutral(message(
                "item-metadata-staged-count",
                &[("count", count.into())],
            )),
            apply_label: if applying {
                label("item-metadata-applying").into()
            } else {
                message("item-metadata-apply-count", &[("count", count.into())])
            },
            apply_enabled: !applying && !has_conflicts,
            apply_busy: applying,
            conflict_message: conflict_text
                .filter(|text| !text.trim().is_empty())
                .map(|text| {
                    ActionStatusMessageDisplay::danger(
                        message(
                            "item-metadata-duplicate-target",
                            &[("targets", text.into())],
                        ),
                        ActionStatusMessageWidth::Conflict,
                    )
                }),
            discard_label: label("item-metadata-discard-staged"),
            show_discard: !applying && count > 0,
        })
    }

    #[must_use]
    pub fn id3_apply_error_display(message: impl Into<String>) -> ActionStatusMessageDisplay {
        ActionStatusMessageDisplay::danger(message, ActionStatusMessageWidth::Action)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntityActionVm {
    pub kind: EntityActionKind,
    pub target: EntityActionTarget,
    pub label: String,
    pub enabled: bool,
    pub tone: EntityActionTone,
    pub payload: Option<String>,
    /// Screen-reader text for [`Self::identity_display`], when the action
    /// must name an owner the shared default text does not know (ADR 0075
    /// Decision B, packet 022). `None` keeps
    /// `IdentityActionDisplayKind::default_a11y_label`.
    identity_a11y_label: Option<String>,
    identity_tooltip: Option<String>,
}

impl EntityActionVm {
    #[must_use]
    pub fn new(
        kind: EntityActionKind,
        target: EntityActionTarget,
        label: impl Into<String>,
        tone: EntityActionTone,
    ) -> Self {
        Self {
            kind,
            target,
            label: label.into(),
            enabled: true,
            tone,
            payload: None,
            identity_a11y_label: None,
            identity_tooltip: None,
        }
    }

    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    #[must_use]
    pub fn with_payload(mut self, payload: impl Into<String>) -> Self {
        self.payload = Some(payload.into());
        self
    }

    /// Sets the screen-reader text of the identity action this becomes
    /// (ADR 0075 Decision B, packet 022 R22-03). A track page's feed
    /// identity section uses this to name the feed as the owner.
    #[must_use]
    pub fn with_identity_a11y_label(mut self, label: impl Into<String>) -> Self {
        self.identity_a11y_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_identity_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.identity_tooltip = Some(tooltip.into());
        self
    }

    /// Accessibility label for screen readers.
    ///
    /// Defaults to the visible label augmented with the action's target so an
    /// icon-only or short-label call site still reads unambiguously. Where the
    /// visible label already encodes the target (e.g. "Remove Feed"), the
    /// returned label is identical to [`Self::label`]. ADR 0038 task 005.
    #[must_use]
    pub fn a11y_label(&self) -> String {
        self.label.clone()
    }

    #[must_use]
    pub fn identity_display(&self, id_prefix: &str) -> Option<IdentityActionDisplay> {
        let payload = self.payload.as_ref()?;
        let kind = match self.kind {
            EntityActionKind::OpenWebsite => IdentityActionDisplayKind::Website,
            EntityActionKind::OpenFunding => IdentityActionDisplayKind::Funding,
            EntityActionKind::CopyNostr => IdentityActionDisplayKind::Nostr,
            EntityActionKind::OpenRss => IdentityActionDisplayKind::Rss,
            EntityActionKind::OpenMusicIndex => IdentityActionDisplayKind::MusicIndex,
            EntityActionKind::MusicIndexUnavailable => {
                IdentityActionDisplayKind::MusicIndexUnavailable
            }
            EntityActionKind::Download
            | EntityActionKind::Remove
            | EntityActionKind::AddToPlaylist
            | EntityActionKind::CompareMetadata
            | EntityActionKind::OpenMusicBrainz => return None,
        };
        let a11y_label = self
            .identity_a11y_label
            .clone()
            .unwrap_or_else(|| kind.default_a11y_label().to_string());
        Some(IdentityActionDisplay {
            id: format!("{id_prefix}-{}:{payload}", kind.slug()),
            kind,
            payload: payload.clone(),
            a11y_label,
            label: self.label.clone(),
            tooltip: self.identity_tooltip.clone(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntityDetailRow {
    pub key: &'static str,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct ReleaseDetailPageVm<'a> {
    pub hero: ReleaseHeroVm<'a>,
    pub detail_scroll_id: &'static str,
    /// The scroll id of this one release (ADR 0084 Decision 1, amended
    /// 2026-10-17). Two release pages, opened one after the other, do
    /// not share one scroll position.
    pub detail_scroll_key: String,
    pub identity_actions: Vec<EntityActionVm>,
    pub identity_action_prefix: &'static str,
    pub actions_a11y_label: &'static str,
    pub summary_facts: Vec<ReleaseFactVm>,
    pub panels: Vec<ReleasePanelVm>,
    pub tracks: TrackListVm<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReleaseHeroVm<'a> {
    pub kind: EntitySurfaceKind,
    pub artwork: Option<&'a ArtworkRef>,
    pub title: &'a str,
    pub artist_credit: Option<&'a str>,
    pub supporting_line: Option<&'a str>,
}

impl ReleaseHeroVm<'_> {
    #[must_use]
    pub fn display(&self) -> ReleaseHeroDisplay {
        ReleaseHeroDisplay {
            kind: self.kind,
            title: self.title.to_string(),
            artist_credit: self.artist_credit.map(str::to_owned),
            data_rows: self
                .supporting_line
                .map(|supporting_line| ReleaseHeaderDataRowVm {
                    // ADR 0077 Decision 6: `publisher_text` is the feed
                    // owner (the `itunes:owner` name), never an artist or
                    // a label. This row opens no page.
                    label: label("item-feed-owner"),
                    value: supporting_line.to_string(),
                    max_lines: 1,
                })
                .into_iter()
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseHeroDisplay {
    pub kind: EntitySurfaceKind,
    pub title: String,
    pub artist_credit: Option<String>,
    pub data_rows: Vec<ReleaseHeaderDataRowVm>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseHeaderDataRowVm {
    pub label: &'static str,
    pub value: String,
    pub max_lines: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseFactVm {
    pub key: &'static str,
    pub value: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleasePanelKind {
    Description,
    Identity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleasePanelVm {
    pub kind: ReleasePanelKind,
    pub title: &'static str,
    pub body: Option<String>,
    pub rows: Vec<EntityDetailRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseTextPanelDisplay {
    pub title: &'static str,
    pub body: String,
}

impl ReleasePanelVm {
    #[must_use]
    pub fn text_display(&self) -> Option<ReleaseTextPanelDisplay> {
        (self.kind == ReleasePanelKind::Description).then(|| ReleaseTextPanelDisplay {
            title: self.title,
            body: self.body.clone().unwrap_or_default(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContributorPanelDisplay {
    pub id: &'static str,
    pub title: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IdentityLinksVm<'a> {
    identity: &'a EntityIdentityLinks,
}

impl<'a> IdentityLinksVm<'a> {
    #[must_use]
    pub const fn new(identity: &'a EntityIdentityLinks) -> Self {
        Self { identity }
    }

    #[must_use]
    pub fn has_any(&self) -> bool {
        self.nostr_npub().is_some() || self.website_url().is_some()
    }

    #[must_use]
    pub fn nostr_npub(&self) -> Option<&'a str> {
        self.identity.nostr_npub.as_deref()
    }

    #[must_use]
    pub fn website_url(&self) -> Option<&'a str> {
        self.identity.website_url.as_deref()
    }

    #[must_use]
    pub fn actions(&self, target: &EntityActionTarget) -> Vec<EntityActionVm> {
        let mut actions = Vec::new();
        if let Some(url) = self.website_url() {
            actions.push(
                EntityActionVm::new(
                    EntityActionKind::OpenWebsite,
                    target.clone(),
                    label("item-identity-website"),
                    EntityActionTone::Quiet,
                )
                .with_payload(url),
            );
        }
        if let Some(npub) = self.nostr_npub() {
            actions.push(
                EntityActionVm::new(
                    EntityActionKind::CopyNostr,
                    target.clone(),
                    label("item-identity-copy-nostr"),
                    EntityActionTone::Quiet,
                )
                .with_payload(npub),
            );
        }
        for funding in &self.identity.funding {
            let display = funding_link_display(funding);
            actions.push(
                EntityActionVm::new(
                    EntityActionKind::OpenFunding,
                    target.clone(),
                    display.label,
                    EntityActionTone::Quiet,
                )
                .with_payload(&funding.url)
                .with_identity_a11y_label(display.a11y_label)
                .with_identity_tooltip(display.tooltip),
            );
        }
        actions
    }
}

/// The host name of a URL, with no user information and no port.
pub(crate) fn funding_link_host(url: &str) -> String {
    let Some((_, authority_and_path)) = url.split_once("://") else {
        return String::new();
    };
    let authority = authority_and_path
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    if host_port.starts_with('[') {
        return host_port
            .split_once(']')
            .map_or_else(String::new, |(host, _)| format!("{host}]"));
    }
    host_port.split(':').next().unwrap_or_default().to_owned()
}

/// The display text of one funding link (ADR 0117 Decision 3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FundingLinkDisplay {
    pub label: String,
    pub tooltip: String,
    pub a11y_label: String,
}

/// The most characters of the text of a funding button (ADR 0117
/// Decision 3).
const FUNDING_LABEL_MAX_CHARS: usize = 32;

/// The text, the tooltip and the accessibility label of a funding link
/// (ADR 0117 Decision 3). A link with no label shows the host name of its
/// URL (musicindex ADR 0100 R-FUND-1). "Support link" is the shared word
/// of musicindex ADR 0087.
#[must_use]
pub fn funding_link_display(link: &FundingLink) -> FundingLinkDisplay {
    let host = funding_link_host(&link.url);
    let full_label = link
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty());
    let text = full_label.unwrap_or(&host);
    let label = if text.chars().count() > FUNDING_LABEL_MAX_CHARS {
        let cut: String = text.chars().take(FUNDING_LABEL_MAX_CHARS - 1).collect();
        format!("{cut}…")
    } else {
        text.to_owned()
    };
    let detail = match full_label {
        Some(full_label) => message(
            "item-funding-detail",
            &[("name", full_label.into()), ("host", host.as_str().into())],
        ),
        None => host.clone(),
    };
    FundingLinkDisplay {
        label,
        tooltip: message(
            "item-funding-tooltip",
            &[("detail", detail.as_str().into())],
        ),
        a11y_label: message("item-funding-accessible", &[("detail", detail.into())]),
    }
}

/// A named feed row under a release page's artist link, for a named feed
/// other than the artist feed (ADR 0085 Decisions 5 and 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamedFeedRowVm {
    /// The role or link state label (ADR 0126 Decision 11.6).
    pub label: String,
    /// The title of the named feed.
    pub value: String,
    /// The stated-sides text for a one-side or conflict row (ADR 0126 Decision 11.6).
    pub detail: Option<String>,
    /// The accessibility label of the row's open action.
    pub a11y_label: String,
    /// The page that the row opens.
    pub target: AlbumNameLinkTarget,
}

impl NamedFeedRowVm {
    /// The separator between the label and the feed title of a row.
    /// The visible text of the row, for example "Label: Sir Libre
    /// Records". The view model owns it, so no renderer joins the label
    /// and the value.
    #[must_use]
    pub fn display_text(&self) -> String {
        message(
            "item-named-feed-row",
            &[
                ("role", self.label.as_str().into()),
                ("name", self.value.as_str().into()),
            ],
        )
    }
}

pub struct ReleaseDetailVm<'a> {
    view: &'a FeedView,
    context: EntitySurfaceContext,
}

// ADR 0075 packet 050 raised this cap from 5 to 6: the "Published" and
// "First track published" facts now both need room beside Release Kind,
// Tracks, Duration and Language.
const MAX_RELEASE_SUMMARY_FACTS: usize = 6;

impl<'a> ReleaseDetailVm<'a> {
    #[must_use]
    pub const fn new(view: &'a FeedView, context: EntitySurfaceContext) -> Self {
        Self { view, context }
    }

    #[must_use]
    pub fn page(&self) -> ReleaseDetailPageVm<'a> {
        ReleaseDetailPageVm {
            hero: self.hero(),
            detail_scroll_id: self.detail_scroll_id(),
            detail_scroll_key: self.detail_scroll_key(),
            identity_actions: self.identity_actions(),
            identity_action_prefix: self.identity_action_prefix(),
            actions_a11y_label: self.actions_a11y_label(),
            summary_facts: self.summary_facts(),
            panels: self.panels(),
            tracks: self.track_list(),
        }
    }

    #[must_use]
    pub fn hero(&self) -> ReleaseHeroVm<'a> {
        ReleaseHeroVm {
            kind: EntitySurfaceKind::Release,
            artwork: self.view.artwork.as_ref(),
            title: self
                .view
                .title
                .as_deref()
                .and_then(hero_text)
                .unwrap_or(label("item-feed-unknown")),
            artist_credit: if self.has_multiple_artist_pages() {
                self.view.artist.as_deref().and_then(hero_text)
            } else {
                None
            },
            supporting_line: self.view.publisher_text.as_deref().and_then(hero_text),
        }
    }

    #[must_use]
    pub fn summary_facts(&self) -> Vec<ReleaseFactVm> {
        let mut facts = Vec::with_capacity(MAX_RELEASE_SUMMARY_FACTS);
        facts.push(ReleaseFactVm {
            key: label("item-metadata-release-kind"),
            // ADR 0084 Decision 5: the fact names the resolved kind, for
            // both origins, in place of the raw stated value.
            value: ReleaseKind::resolve(self.view.release_kind.as_deref(), self.view.track_count())
                .label(localization::language()),
        });
        // ADR 0075 packet 050, operator decision D50-1: the feed's own
        // publication date, named with the provider that supplied it.
        if let Some(date) = self.view.published.as_deref() {
            let value = match self.view.published_source {
                Some(source) => message(
                    "item-metadata-date-source",
                    &[("date", date.into()), ("source", source.into())],
                ),
                None => date.to_string(),
            };
            facts.push(ReleaseFactVm {
                key: label("item-metadata-published"),
                value,
            });
        }
        // ADR 0075 packet 050, operator decision D50-2: the MusicIndex
        // oldest-item date shows as a derived fact, named with its source.
        // This is never a release date, and the page shows no "Release
        // Date" fact from `release_date`.
        if let Some(date) = self.view.release_date.and_then(fmt_date) {
            facts.push(ReleaseFactVm {
                key: label("item-metadata-first-track-published"),
                value: message("item-metadata-first-track-date", &[("date", date.into())]),
            });
        }
        if let Some(count) = self.view.episode_count {
            facts.push(ReleaseFactVm {
                key: label("library-list-title-tracks"),
                value: usize::try_from(count).map_or_else(
                    |_| count.to_string(),
                    |count| message("item-metadata-track-count", &[("count", count.into())]),
                ),
            });
        }
        if let Some(duration) = self.total_duration_fact() {
            facts.push(ReleaseFactVm {
                key: label("item-metadata-duration"),
                value: duration,
            });
        }
        if let Some(language) = nonempty(self.view.language.as_deref()) {
            facts.push(ReleaseFactVm {
                key: label("item-metadata-language"),
                value: language.to_string(),
            });
        }
        if self.view.explicit == Some(true) {
            facts.push(ReleaseFactVm {
                key: label("item-metadata-explicit"),
                value: label("item-metadata-explicit-yes").to_string(),
            });
        }
        facts.truncate(MAX_RELEASE_SUMMARY_FACTS);
        facts
    }

    #[must_use]
    pub fn panels(&self) -> Vec<ReleasePanelVm> {
        let mut panels = Vec::with_capacity(2);
        if let Some(description) = nonempty(self.view.description.as_deref()) {
            panels.push(ReleasePanelVm {
                kind: ReleasePanelKind::Description,
                title: label("item-metadata-description"),
                body: Some(description.to_string()),
                rows: Vec::new(),
            });
        }

        let identity_rows = self.identity_panel_rows();
        if !identity_rows.is_empty() {
            panels.push(ReleasePanelVm {
                kind: ReleasePanelKind::Identity,
                title: label("item-metadata-identity"),
                body: None,
                rows: identity_rows,
            });
        }
        panels
    }

    #[must_use]
    pub fn title(&self) -> String {
        self.view
            .title
            .clone()
            .unwrap_or_else(|| label("item-feed-unknown").to_string())
    }

    #[must_use]
    pub fn identity_actions(&self) -> Vec<EntityActionVm> {
        let Some(id) = self.view.id.clone() else {
            return Vec::new();
        };

        let feed_guid = self.view.feed_guid.clone().or_else(|| match &id {
            FeedRef::Musicindex(guid) => Some(guid.clone()),
            FeedRef::LocalFeedId(_) => None,
        });
        let target = EntityActionTarget::Feed(id);
        let mut actions = IdentityLinksVm::new(&self.view.identity).actions(&target);
        if let Some(feed_url) = nonempty(self.view.feed_url.as_deref()) {
            actions.push(
                EntityActionVm::new(
                    EntityActionKind::OpenRss,
                    target.clone(),
                    label("item-identity-rss"),
                    EntityActionTone::Quiet,
                )
                .with_payload(feed_url),
            );
        }
        let musicindex_action = feed_guid.as_deref().map_or_else(
            || {
                EntityActionVm::new(
                    EntityActionKind::MusicIndexUnavailable,
                    target.clone(),
                    musicindex_not_in_index_label(),
                    EntityActionTone::Quiet,
                )
                .with_payload(MUSICINDEX_NOT_IN_INDEX_ID)
            },
            |guid| {
                EntityActionVm::new(
                    EntityActionKind::OpenMusicIndex,
                    target.clone(),
                    label("item-identity-open-index"),
                    EntityActionTone::Quiet,
                )
                .with_payload(crate::view_models::musicindex_link::page_url(
                    crate::view_models::musicindex_link::MusicIndexTarget::Feed(guid),
                ))
            },
        );
        actions.push(musicindex_action);
        actions
    }

    #[must_use]
    pub const fn identity_action_prefix(&self) -> &'static str {
        match self.context {
            EntitySurfaceContext::Discover => "discover-feed",
            EntitySurfaceContext::Library => "library-feed",
        }
    }

    /// The `role_agreement` value that tells that both sides agree on the
    /// role of a named feed link (ADR 0085 Decision 6).
    const ROLE_AGREEMENT_BOTH: &'static str = "both";
    fn artist_pages(&self) -> Vec<ArtistPage> {
        artist_pages(
            &self.view.named_feeds,
            self.view.artist.as_deref().unwrap_or_default(),
        )
    }

    pub(crate) fn has_multiple_artist_pages(&self) -> bool {
        self.artist_pages().len() > 1
    }

    /// Gives the credit link when the release has at most one artist page
    #[must_use]
    pub fn name_links(&self) -> Vec<AlbumNameLinkVm> {
        let Some(artist) = self.view.artist.as_deref().and_then(hero_text) else {
            return Vec::new();
        };
        let feeds = &self.view.named_feeds;
        let (target, note) = match self.artist_pages().as_slice() {
            [page] => (
                AlbumNameLinkTarget::Publisher(feeds[page.feed_index].feed_guid.clone()),
                (page.kind == ArtistPageKind::FromRelease)
                    .then(|| label("library-artist-row-inferred").to_owned()),
            ),
            [] => (AlbumNameLinkTarget::Artist(artist.to_owned()), None),
            _ => return Vec::new(),
        };
        let a11y_label = match &target {
            AlbumNameLinkTarget::Publisher(_) if note.is_some() => message(
                "item-artist-page-from-release-accessible",
                &[("artist", artist.into())],
            ),
            AlbumNameLinkTarget::Publisher(_) => {
                message("item-artist-page-accessible", &[("artist", artist.into())])
            }
            _ => message("item-artist-name-accessible", &[("artist", artist.into())]),
        };
        vec![AlbumNameLinkVm {
            label: artist.to_owned(),
            a11y_label,
            note,
            target,
        }]
    }

    /// Gives named feed rows in RSS sequence, with multiple artist pages first
    #[must_use]
    pub fn named_feed_rows(&self) -> Vec<NamedFeedRowVm> {
        let feeds = &self.view.named_feeds;
        let pages = self.artist_pages();
        let mut rows = Vec::new();
        if pages.len() > 1 {
            rows.extend(pages.iter().map(|page| {
                let feed = &feeds[page.feed_index];
                let title = Self::named_feed_title(feed);
                NamedFeedRowVm {
                    label: label("item-metadata-artist").to_owned(),
                    a11y_label: message(
                        "item-artist-page-accessible",
                        &[("artist", title.as_str().into())],
                    ),
                    value: title,
                    detail: (page.kind == ArtistPageKind::FromRelease)
                        .then(|| label("item-named-feed-role-from-release-note").to_owned()),
                    target: AlbumNameLinkTarget::Publisher(feed.feed_guid.clone()),
                }
            }));
        }
        rows.extend(
            feeds
                .iter()
                .filter(|feed| {
                    !pages
                        .iter()
                        .any(|page| feeds[page.feed_index].feed_guid == feed.feed_guid)
                })
                .map(Self::named_feed_row),
        );
        rows
    }

    fn named_feed_title(feed: &NamedFeed) -> String {
        nonempty(feed.title.as_deref()).map_or_else(|| feed.feed_guid.clone(), str::to_owned)
    }

    fn named_feed_row(feed: &NamedFeed) -> NamedFeedRowVm {
        let title = Self::named_feed_title(feed);
        let target = AlbumNameLinkTarget::Publisher(feed.feed_guid.clone());
        let a11y_label = message(
            "item-named-feed-open-accessible",
            &[("name", title.as_str().into())],
        );
        if feed.role_agreement.as_deref() == Some(Self::ROLE_AGREEMENT_BOTH) {
            // Only a known role gives a row label (musicindex ADR 0097
            // R-ROLE-3). A feed with no known role is an "Also named" row.
            let words: Vec<String> = known_roles(feed.role.as_deref())
                .into_iter()
                .map(|role| role.screen_word(localization::language()).to_lowercase())
                .collect();
            let label = if words.is_empty() {
                label("item-named-feed-other").to_owned()
            } else {
                capitalize_first(&role_list_text(&words))
            };
            return NamedFeedRowVm {
                label,
                value: title,
                detail: None,
                a11y_label,
                target,
            };
        }
        if matches!(
            feed.role_agreement.as_deref(),
            Some("one_side" | "conflict")
        ) {
            let detail =
                stated_sides_text(&title, feed.feed_rel.as_deref(), feed.album_rel.as_deref());
            let (label, detail) = if feed.role_agreement.as_deref() == Some("conflict") {
                (
                    label("item-named-feed-conflict"),
                    message(
                        "item-named-feed-conflict-detail",
                        &[("sides", detail.into())],
                    ),
                )
            } else {
                (label("item-named-feed-role-from-release"), detail)
            };
            return NamedFeedRowVm {
                label: label.to_owned(),
                value: title,
                detail: Some(detail),
                a11y_label,
                target,
            };
        }
        NamedFeedRowVm {
            label: label("item-named-feed-other").to_owned(),
            value: title,
            detail: None,
            a11y_label,
            target,
        }
    }

    #[must_use]
    pub fn actions_a11y_label(&self) -> &'static str {
        match self.context {
            EntitySurfaceContext::Discover => label("item-release-feed-actions-accessible"),
            EntitySurfaceContext::Library => label("item-release-library-actions-accessible"),
        }
    }

    /// The scroll id of this one release: the page scroll id and the
    /// release identity, the feed GUID first, then the feed URL, then the
    /// title (ADR 0084 Decision 1, amended 2026-10-17).
    #[must_use]
    pub fn detail_scroll_key(&self) -> String {
        let identity = self
            .view
            .feed_guid
            .as_deref()
            .or(self.view.feed_url.as_deref())
            .or(self.view.title.as_deref())
            .unwrap_or_default();
        format!("{}:{identity}", self.detail_scroll_id())
    }

    #[must_use]
    pub const fn detail_scroll_id(&self) -> &'static str {
        match self.context {
            EntitySurfaceContext::Discover => "discover-feed-detail",
            EntitySurfaceContext::Library => "album-detail-scroll",
        }
    }

    #[must_use]
    pub fn contributors(&self) -> ContributorListVm<'a> {
        ContributorListVm::new(&self.view.contributors, self.context)
    }

    #[must_use]
    pub fn contributor_panel_display(&self) -> ContributorPanelDisplay {
        ContributorPanelDisplay {
            id: match self.context {
                EntitySurfaceContext::Discover => "discover-contributors",
                EntitySurfaceContext::Library => "library-contributors",
            },
            title: label("item-contributors-title"),
        }
    }

    #[must_use]
    pub fn track_list(&self) -> TrackListVm<'a> {
        TrackListVm::new(&self.view.tracks)
    }

    #[must_use]
    fn total_duration_fact(&self) -> Option<String> {
        let total = self
            .view
            .tracks
            .iter()
            .filter_map(|track| track.duration_secs)
            .sum::<i32>();
        (total > 0).then(|| fmt_runtime(total))
    }

    #[must_use]
    fn identity_panel_rows(&self) -> Vec<EntityDetailRow> {
        let mut rows = Vec::with_capacity(4);
        if let Some(website) = nonempty(self.view.identity.website_url.as_deref()) {
            rows.push(EntityDetailRow {
                key: label("item-identity-website"),
                value: website.to_string(),
            });
        }
        if let Some(npub) = nonempty(self.view.identity.nostr_npub.as_deref()) {
            rows.push(EntityDetailRow {
                key: label("item-identity-nostr"),
                value: npub.to_string(),
            });
        }
        if let Some(feed_url) = nonempty(self.view.feed_url.as_deref()) {
            rows.push(EntityDetailRow {
                key: label("item-identity-feed-url"),
                value: feed_url.to_string(),
            });
        }
        if let Some(guid) = nonempty(self.view.feed_guid.as_deref()) {
            rows.push(EntityDetailRow {
                key: label("item-identity-guid"),
                value: guid.to_string(),
            });
        }
        rows
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributorRowVm<'a> {
    contributor: &'a ContributorView,
    context: EntitySurfaceContext,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContributorIdentityActionKind {
    Website,
    Nostr,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributorIdentityActionDisplay {
    pub id: String,
    pub kind: ContributorIdentityActionKind,
    pub target: String,
    pub a11y_label: String,
}

impl ContributorIdentityActionKind {
    /// Default screen-reader label for a contributor identity action.
    #[must_use]
    pub fn default_a11y_label(self) -> &'static str {
        match self {
            Self::Website => label("item-contributor-open-website-accessible"),
            Self::Nostr => label("item-contributor-copy-nostr-accessible"),
        }
    }
}

impl<'a> ContributorRowVm<'a> {
    #[must_use]
    pub const fn new(contributor: &'a ContributorView, context: EntitySurfaceContext) -> Self {
        Self {
            contributor,
            context,
        }
    }

    fn name_key(&self) -> &str {
        nonempty(self.contributor.name.as_deref()).unwrap_or("Unknown")
    }

    #[must_use]
    pub fn display_name(&self) -> String {
        nonempty(self.contributor.name.as_deref()).map_or_else(
            || label("item-contributor-unnamed").to_string(),
            str::to_string,
        )
    }

    /// The role as the feed gives it. A row key uses this value.
    fn feed_role(&self) -> Option<&'a str> {
        nonempty(self.contributor.role.as_deref())
    }

    /// The shown name of the role (musicindex ADR 0162 R-LANG-10).
    #[must_use]
    pub fn role_label(&self) -> Option<String> {
        credit_role_name(self.contributor, localization::language())
    }

    #[must_use]
    pub fn full_label(&self) -> String {
        let name = self.display_name();
        match self.role_label() {
            Some(role) => message(
                "item-contributor-name-role",
                &[("name", name.into()), ("role", role.into())],
            ),
            None => name,
        }
    }

    #[must_use]
    pub fn identity_actions(&self) -> Vec<ContributorIdentityActionDisplay> {
        let id_prefix = self.identity_action_prefix();
        let name = self.name_key();
        let id_label = match self.feed_role() {
            Some(role) => format!("{name} ({role})"),
            None => name.to_owned(),
        };
        let mut actions = Vec::new();
        if let Some(href) = self.href() {
            actions.push(ContributorIdentityActionDisplay {
                id: format!("{id_prefix}-website:{id_label}:{href}"),
                kind: ContributorIdentityActionKind::Website,
                target: href.to_string(),
                a11y_label: ContributorIdentityActionKind::Website
                    .default_a11y_label()
                    .to_string(),
            });
        }
        if let Some(npub) = self.nostr_npub() {
            actions.push(ContributorIdentityActionDisplay {
                id: format!("{id_prefix}-nostr:{id_label}:{npub}"),
                kind: ContributorIdentityActionKind::Nostr,
                target: npub.to_string(),
                a11y_label: ContributorIdentityActionKind::Nostr
                    .default_a11y_label()
                    .to_string(),
            });
        }
        actions
    }

    #[must_use]
    pub const fn identity_action_prefix(&self) -> &'static str {
        match self.context {
            EntitySurfaceContext::Discover => "contributor",
            EntitySurfaceContext::Library => "library-contributor",
        }
    }

    #[must_use]
    pub fn href(&self) -> Option<&'a str> {
        self.contributor.href.as_deref()
    }

    #[must_use]
    pub fn image_url(&self) -> Option<&'a str> {
        self.contributor.image_url.as_deref()
    }

    #[must_use]
    pub fn nostr_npub(&self) -> Option<&'a str> {
        self.contributor.nostr_npub.as_deref()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContributorListVm<'a> {
    contributors: &'a [ContributorView],
    context: EntitySurfaceContext,
}

impl<'a> ContributorListVm<'a> {
    #[must_use]
    pub const fn new(contributors: &'a [ContributorView], context: EntitySurfaceContext) -> Self {
        Self {
            contributors,
            context,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.contributors.is_empty()
    }

    #[must_use]
    pub fn people(&self) -> Vec<ContributorPersonVm<'a>> {
        let mut grouped = BTreeMap::<String, Vec<ContributorRowVm<'a>>>::new();
        for contributor in self.contributors {
            let row = ContributorRowVm::new(contributor, self.context);
            grouped
                .entry(row.name_key().to_owned())
                .or_default()
                .push(row);
        }
        grouped
            .into_iter()
            .map(|(name, contributors)| ContributorPersonVm { name, contributors })
            .collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributorPersonVm<'a> {
    name: String,
    contributors: Vec<ContributorRowVm<'a>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributorRoleRowVm {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributorPersonRowDisplay {
    pub id: String,
    pub name: String,
    pub href: Option<String>,
}

impl<'a> ContributorPersonVm<'a> {
    #[must_use]
    pub fn name(&self) -> &str {
        self.primary()
            .and_then(|row| nonempty(row.contributor.name.as_deref()))
            .unwrap_or_else(|| label("item-contributor-unnamed"))
    }

    #[must_use]
    pub fn row_id(&self) -> String {
        format!("contributor:{}", self.name)
    }

    #[must_use]
    pub fn row_display(&self) -> ContributorPersonRowDisplay {
        ContributorPersonRowDisplay {
            id: self.row_id(),
            name: self.name().to_owned(),
            href: self
                .primary()
                .and_then(ContributorRowVm::href)
                .map(str::to_string),
        }
    }

    #[must_use]
    pub fn primary(&self) -> Option<&ContributorRowVm<'a>> {
        self.contributors.first()
    }

    #[must_use]
    pub fn roles(&self) -> Vec<String> {
        self.distinct_roles()
            .into_iter()
            .map(|(role, _)| role)
            .collect()
    }

    /// Each shown role one time, with the first credit that has it. "Editor"
    /// of two groups can give two names (musicindex ADR 0162 R-LANG-10 item 5).
    fn distinct_roles(&self) -> Vec<(String, &ContributorRowVm<'a>)> {
        let mut seen = std::collections::HashSet::new();
        self.contributors
            .iter()
            .filter_map(|contributor| {
                let role = contributor
                    .role_label()
                    .unwrap_or_else(|| label("item-contributor-role-fallback").to_owned());
                seen.insert(role.clone()).then_some((role, contributor))
            })
            .collect()
    }

    /// The role rows. Each id has the feed role and the feed group, so it does
    /// not change with the language.
    #[must_use]
    pub fn role_rows(&self) -> Vec<ContributorRoleRowVm> {
        self.distinct_roles()
            .into_iter()
            .map(|(role, credit)| {
                let id_role = credit.feed_role().unwrap_or("Contributor");
                let id_group = nonempty(credit.contributor.group_name.as_deref())
                    .map_or_else(String::new, |group| format!(":{group}"));
                ContributorRoleRowVm {
                    id: format!("contributor-role:{}:{id_role}{id_group}", self.name),
                    label: message("item-contributor-role-row", &[("role", role.into())]),
                }
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TrackListVm<'a> {
    tracks: &'a [TrackView],
}

impl<'a> TrackListVm<'a> {
    #[must_use]
    pub const fn new(tracks: &'a [TrackView]) -> Self {
        Self { tracks }
    }

    #[must_use]
    pub fn title(&self) -> &'static str {
        label("library-list-title-tracks")
    }

    #[must_use]
    pub fn summary(&self) -> String {
        let count = self.tracks.len();
        let total: i32 = self
            .tracks
            .iter()
            .filter_map(|track| track.duration_secs)
            .sum();
        track_list_summary(count, total)
    }
}

pub(super) fn track_list_summary(count: usize, total: i32) -> String {
    if total > 0 {
        message(
            "item-track-list-summary-runtime",
            &[
                ("count", count.into()),
                ("runtime", fmt_runtime(total).into()),
            ],
        )
    } else {
        message("item-track-list-summary", &[("count", count.into())])
    }
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn hero_text(value: &str) -> Option<&str> {
    let value = nonempty(Some(value))?;
    (!is_machine_text(value)).then_some(value)
}

fn is_machine_text(value: &str) -> bool {
    value.contains('\n')
        || value.contains('\r')
        || is_raw_url(value)
        || value.to_ascii_lowercase().starts_with("npub1")
        || is_long_machine_identifier(value)
}

fn is_raw_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("://") || lower.starts_with("www.")
}

fn is_long_machine_identifier(value: &str) -> bool {
    value.len() >= 32
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::{EntityIdentityLinks, FundingLink, IdentityIdFact, IdentityLinkFact};

    fn feed_view() -> FeedView {
        FeedView {
            id: Some(FeedRef::Musicindex("feed-guid".into())),
            feed_guid: Some("feed-guid".into()),
            title: Some("Release".into()),
            feed_url: Some("https://feeds.example.test/rss.xml".into()),
            artist: Some("Artist".into()),
            release_kind: Some("album".into()),
            publisher_text: Some("Publisher".into()),
            description: Some("Release description".into()),
            language: Some("en".into()),
            explicit: Some(true),
            episode_count: Some(2),
            identity: EntityIdentityLinks::from_source_facts(
                Some("https://example.test/art.jpg".into()),
                vec![IdentityLinkFact {
                    link_type: Some("website".into()),
                    url: Some("https://example.test".into()),
                    ..IdentityLinkFact::default()
                }],
                vec![IdentityIdFact {
                    scheme: Some("nostr_npub".into()),
                    value: Some("npub1artist".into()),
                    ..IdentityIdFact::default()
                }],
            ),
            contributors: vec![
                ContributorView {
                    name: Some("Alice".into()),
                    role: Some("vocals".into()),
                    group_name: Some("Band".into()),
                    href: Some("https://example.test/alice".into()),
                    image_url: Some("https://example.test/alice.jpg".into()),
                    nostr_npub: Some("npub1alice".into()),
                },
                ContributorView {
                    name: Some("Bob".into()),
                    role: Some("drums".into()),
                    group_name: Some("Band".into()),
                    ..ContributorView::default()
                },
            ],
            tracks: vec![
                TrackView {
                    id: Some(TrackRef::Musicindex("track-1".into())),
                    track_guid: Some("track-1".into()),
                    title: Some("One".into()),
                    track_number: Some(1),
                    duration_secs: Some(65),
                    ..TrackView::default()
                },
                TrackView {
                    id: Some(TrackRef::Musicindex("track-2".into())),
                    track_guid: Some("track-2".into()),
                    title: Some("Two".into()),
                    track_number: Some(2),
                    duration_secs: Some(120),
                    ..TrackView::default()
                },
            ],
            ..FeedView::default()
        }
    }

    #[test]
    fn adr_0162_item_count_messages() {
        use crate::localization::Value;

        for (key, expected) in [
            ("item-metadata-track-count", ["0", "1", "2", "1,000"]),
            (
                "item-track-list-summary",
                ["0 total", "1 total", "2 total", "1,000 total"],
            ),
            (
                "item-track-list-summary-runtime",
                [
                    "0 total · 3 min",
                    "1 total · 3 min",
                    "2 total · 3 min",
                    "1,000 total · 3 min",
                ],
            ),
            (
                "item-metadata-staged-count",
                [
                    "0 staged tag edits",
                    "1 staged tag edit",
                    "2 staged tag edits",
                    "1,000 staged tag edits",
                ],
            ),
            (
                "item-metadata-apply-count",
                [
                    "Apply tags (0)",
                    "Apply tags (1)",
                    "Apply tags (2)",
                    "Apply tags (1,000)",
                ],
            ),
        ] {
            for (count, expected) in [0, 1, 2, 1_000].into_iter().zip(expected) {
                let values = [("count", Value::Count(count)), ("runtime", "3 min".into())];
                assert_eq!(message(key, &values), expected, "{key}");
            }
        }

        for (count, targets, expected) in [
            (0, "", "Resolve duplicate ID3 targets: "),
            (1, "TIT2", "Resolve duplicate ID3 target: TIT2"),
            (2, "TIT2; TPE1", "Resolve duplicate ID3 targets: TIT2; TPE1"),
        ] {
            assert_eq!(
                message(
                    "item-metadata-resolve-duplicate-target",
                    &[("count", count.into()), ("targets", targets.into())],
                ),
                expected,
            );
        }
    }

    #[test]
    fn adr_0162_item_messages_keep_the_complete_english_text() {
        let values = [
            ("album", "Blue".into()),
            ("artist", "Alice".into()),
            ("date", "Apr 5, 2024".into()),
            ("detail", "Support - example.com".into()),
            ("duration", "3:30".into()),
            ("error", "offline".into()),
            ("host", "example.com".into()),
            ("name", "Alice".into()),
            ("owner", "Feed One".into()),
            ("role", "vocals".into()),
            ("selection", "Blue".into()),
            ("sides", "Alice: label · the album: no role".into()),
            ("source", "RSS".into()),
            ("targets", "TIT2; TPE1".into()),
            ("title", "Blue".into()),
        ];
        for (key, expected) in [
            (
                "item-metadata-apply-failed",
                "Error applying ID3 edits: offline",
            ),
            (
                "item-metadata-duplicate-target",
                "Duplicate target: TIT2; TPE1",
            ),
            ("item-funding-detail", "Alice - example.com"),
            (
                "item-funding-tooltip",
                "Support link: Support - example.com",
            ),
            (
                "item-funding-accessible",
                "Open support link: Support - example.com",
            ),
            ("item-named-feed-row", "vocals: Alice"),
            ("item-metadata-date-source", "Apr 5, 2024 (RSS)"),
            (
                "item-metadata-first-track-date",
                "Apr 5, 2024 (Music Index)",
            ),
            (
                "item-artist-page-from-release-accessible",
                "Open the artist page of Alice, role from the release",
            ),
            (
                "item-artist-page-accessible",
                "Open the artist page of Alice",
            ),
            ("item-artist-name-accessible", "Open the artist Alice"),
            ("item-named-feed-open-accessible", "Open the page of Alice"),
            (
                "item-named-feed-conflict-detail",
                "Alice: label · the album: no role · the link does not count",
            ),
            ("item-contributor-name-role", "Alice (vocals)"),
            ("item-contributor-role-row", "- vocals"),
            ("item-track-album-open-accessible", "Open the album Blue"),
            ("item-feed-website", "Feed One website"),
            ("item-feed-website-accessible", "Open Feed One website"),
            ("item-feed-nostr", "Feed One Nostr key"),
            ("item-feed-nostr-accessible", "Copy Feed One Nostr key"),
            ("item-track-row-accessible", "Blue, 3:30"),
            ("item-musicbrainz-picker", "MusicBrainz: Blue"),
            (
                "item-copy-feed-read-failed",
                "App could not read the album of this track from Music Index: offline",
            ),
            ("item-track-download-error", "Download error: offline"),
            ("item-track-remove-error", "Remove error: offline"),
        ] {
            assert_eq!(message(key, &values), expected, "{key}");
        }
    }

    #[test]
    fn adr_0117_funding_link_display_uses_label_host_and_support_link_copy() {
        let short = funding_link_display(&FundingLink {
            url: "https://fountain.fm:8080/support/page".into(),
            label: Some("Tip jar".into()),
        });
        let long = funding_link_display(&FundingLink {
            url: "https://fountain.fm:8080/support/page".into(),
            label: Some("0123456789012345678901234567890123456789".into()),
        });
        let unlabeled = funding_link_display(&FundingLink {
            url: "https://fountain.fm:8080/support/page".into(),
            label: None,
        });

        assert_eq!(short.label, "Tip jar");
        assert_eq!(short.tooltip, "Support link: Tip jar - fountain.fm");
        assert_eq!(short.a11y_label, "Open support link: Tip jar - fountain.fm");
        assert_eq!(long.label, "0123456789012345678901234567890…");
        assert_eq!(unlabeled.label, "fountain.fm");
        assert_eq!(unlabeled.tooltip, "Support link: fountain.fm");
        assert_eq!(unlabeled.a11y_label, "Open support link: fountain.fm");
    }

    #[test]
    fn adr_0117_release_header_places_funding_links_before_rss() {
        let mut feed = feed_view();
        feed.identity.funding = vec![
            FundingLink {
                url: "https://fountain.fm/artist".into(),
                label: Some("Artist support".into()),
            },
            FundingLink {
                url: "https://ko-fi.com/artist".into(),
                label: None,
            },
        ];

        let actions =
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).identity_actions();

        assert_eq!(
            actions
                .iter()
                .map(|action| action.kind.clone())
                .collect::<Vec<_>>(),
            vec![
                EntityActionKind::OpenWebsite,
                EntityActionKind::CopyNostr,
                EntityActionKind::OpenFunding,
                EntityActionKind::OpenFunding,
                EntityActionKind::OpenRss,
                EntityActionKind::OpenMusicIndex,
            ]
        );
        assert_eq!(
            actions[2].payload.as_deref(),
            Some("https://fountain.fm/artist")
        );
        assert_eq!(
            actions[3].payload.as_deref(),
            Some("https://ko-fi.com/artist")
        );
    }

    #[test]
    fn release_page_contract_exposes_canonical_zones() {
        let feed = feed_view();
        let page = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();

        assert_eq!(page.hero.kind, EntitySurfaceKind::Release);
        assert_eq!(page.hero.title, "Release");
        assert_eq!(page.identity_actions.len(), 4);
        assert!(!page.summary_facts.is_empty());
        assert!(!page.panels.is_empty());
        assert!(page.tracks.summary().starts_with("2 total"));
    }

    #[test]
    fn release_page_hero_excludes_machine_values_and_descriptions() {
        let mut feed = feed_view();
        let long_guid = "0123456789abcdef0123456789abcdef".to_string();
        feed.feed_guid = Some(long_guid.clone());
        feed.feed_url = Some("https://feeds.example.test/rss.xml".into());
        feed.title = Some("https://example.test/release".into());
        feed.artist = Some("npub1artistmachinevalue".into());
        feed.publisher_text = Some(long_guid.clone());
        feed.description = Some("First line\nSecond line".into());

        let page = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();
        let link_labels = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover)
            .name_links()
            .into_iter()
            .map(|link| link.label)
            .collect::<Vec<_>>();
        let hero_text = [Some(page.hero.title), page.hero.supporting_line]
            .into_iter()
            .flatten()
            .map(str::to_owned)
            .chain(link_labels)
            .collect::<Vec<_>>()
            .join(" ");

        assert_eq!(page.hero.title, "Unknown Feed");
        assert!(!hero_text.contains("https://"));
        assert!(!hero_text.contains("npub1"));
        assert!(!hero_text.contains(&long_guid));
        assert!(!hero_text.contains("First line"));
        assert!(!hero_text.contains('\n'));
        assert!(page.panels.iter().any(|panel| {
            panel.kind == ReleasePanelKind::Description
                && panel.body.as_deref() == Some("First line\nSecond line")
        }));
        assert!(page.panels.iter().any(|panel| {
            panel.kind == ReleasePanelKind::Identity
                && panel.rows.iter().any(|row| row.value == long_guid)
        }));
    }

    #[test]
    fn release_page_summary_facts_are_ordered_and_capped() {
        let mut feed = feed_view();
        feed.published = Some("Apr 1, 2024".into());
        feed.published_source = Some("RSS");
        feed.release_date = Some(1_712_275_200);

        let facts = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).summary_facts();

        // ADR 0075 packet 050: "Published" and "First track published" are
        // two separate facts, each named with its source. The cap of 6
        // still drops the least important fact, "Explicit".
        assert_eq!(facts.len(), 6);
        assert_eq!(
            facts
                .iter()
                .map(|fact| (fact.key, fact.value.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("Release Kind", "Album"),
                ("Published", "Apr 1, 2024 (RSS)"),
                ("First track published", "Apr 5, 2024 (Music Index)"),
                ("Tracks", "2"),
                ("Duration", "3 min"),
                ("Language", "en"),
            ]
        );
    }

    /// R7-02 (ADR 0084 Decision 5): the release page names the resolved
    /// kind. An Index feed that states no kind and has one loaded track
    /// shows "Single". A Library album with five tracks shows "Album",
    /// read from its track list, not from its stated episode count.
    #[test]
    fn adr_0084_release_kind_r7_02_summary_facts_name_the_resolved_kind() {
        let mut single = feed_view();
        single.release_kind = Some("unknown".into());
        single.tracks.truncate(1);
        single.episode_count = Some(1);
        let facts = ReleaseDetailVm::new(&single, EntitySurfaceContext::Discover).summary_facts();
        assert_eq!(
            facts
                .iter()
                .find(|fact| fact.key == "Release Kind")
                .map(|fact| fact.value.as_str()),
            Some("Single")
        );

        let mut album = feed_view();
        album.release_kind = None;
        album.tracks = (1..=5)
            .map(|number| TrackView {
                track_number: Some(number),
                ..TrackView::default()
            })
            .collect();
        album.episode_count = Some(5);
        let facts = ReleaseDetailVm::new(&album, EntitySurfaceContext::Library).summary_facts();
        assert_eq!(
            facts
                .iter()
                .find(|fact| fact.key == "Release Kind")
                .map(|fact| fact.value.as_str()),
            Some("Album")
        );
    }

    /// R50-03 (ADR 0075 packet 050): the album view model exposes no
    /// "Published" fact when the view carries no publication date.
    #[test]
    fn adr_0075_feed_dates_r50_03_album_view_model_omits_published_fact_when_absent() {
        let feed = feed_view();
        let facts = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).summary_facts();
        assert!(!facts.iter().any(|fact| fact.key == "Published"));
    }

    /// R50-05 (ADR 0075 packet 050): the album view model shows no "Release
    /// Date" fact from `release_date`. It shows "First track published"
    /// instead, named with `MusicIndex` as its source, only when
    /// `release_date` carries a value.
    #[test]
    fn adr_0075_feed_dates_r50_05_release_date_becomes_first_track_published() {
        let mut feed = feed_view();
        feed.release_date = Some(1_712_275_200);
        let facts = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).summary_facts();
        assert!(!facts.iter().any(|fact| fact.key == "Release Date"));
        assert!(facts
            .iter()
            .any(|fact| fact.key == "First track published"
                && fact.value == "Apr 5, 2024 (Music Index)"));

        feed.release_date = None;
        let facts = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).summary_facts();
        assert!(!facts.iter().any(|fact| fact.key == "First track published"));
    }

    #[test]
    fn release_page_places_description_in_one_panel_only() {
        let feed = feed_view();
        let page = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();
        let description_panels = page
            .panels
            .iter()
            .filter(|panel| panel.kind == ReleasePanelKind::Description)
            .collect::<Vec<_>>();

        assert_eq!(description_panels.len(), 1);
        assert_eq!(
            description_panels[0].body.as_deref(),
            Some("Release description")
        );
        assert_ne!(page.hero.title, "Release description");
        assert_ne!(page.hero.supporting_line, Some("Release description"));
        assert!(page
            .summary_facts
            .iter()
            .all(|fact| fact.value != "Release description"));
    }

    #[test]
    fn release_hero_vm_projects_header_display_contract() {
        let feed = feed_view();
        let page = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();

        assert_eq!(
            page.hero.display(),
            ReleaseHeroDisplay {
                kind: EntitySurfaceKind::Release,
                title: "Release".into(),
                artist_credit: None,
                data_rows: vec![ReleaseHeaderDataRowVm {
                    label: "Feed owner",
                    value: "Publisher".into(),
                    max_lines: 1,
                }],
            }
        );

        let hero = ReleaseHeroVm {
            kind: EntitySurfaceKind::Release,
            artwork: None,
            title: "Untitled",
            artist_credit: None,
            supporting_line: None,
        };
        assert_eq!(
            hero.display(),
            ReleaseHeroDisplay {
                kind: EntitySurfaceKind::Release,
                title: "Untitled".into(),
                artist_credit: None,
                data_rows: Vec::new(),
            }
        );
    }

    /// R5-01 (ADR 0077 Decision 6): the album hero shows `publisher_text` as
    /// feed owner text. `ReleaseHeaderDataRowVm` carries a label and a
    /// value only, so this row has no action and opens no page.
    #[test]
    fn adr_0077_feed_owner_hero_row_labels_publisher_text_as_feed_owner() {
        let mut feed = feed_view();
        feed.publisher_text = Some("Wavlake".into());
        let page = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();

        let data_rows = page.hero.display().data_rows;
        assert_eq!(
            data_rows,
            vec![ReleaseHeaderDataRowVm {
                label: "Feed owner",
                value: "Wavlake".into(),
                max_lines: 1,
            }]
        );
    }

    #[test]
    fn release_panel_vm_projects_description_text_display() {
        let panel = ReleasePanelVm {
            kind: ReleasePanelKind::Description,
            title: "Description",
            body: Some("Release description".into()),
            rows: Vec::new(),
        };
        assert_eq!(
            panel.text_display(),
            Some(ReleaseTextPanelDisplay {
                title: "Description",
                body: "Release description".into(),
            })
        );

        let panel = ReleasePanelVm {
            kind: ReleasePanelKind::Description,
            title: "Description",
            body: None,
            rows: Vec::new(),
        };
        assert_eq!(
            panel.text_display(),
            Some(ReleaseTextPanelDisplay {
                title: "Description",
                body: String::new(),
            })
        );

        let panel = ReleasePanelVm {
            kind: ReleasePanelKind::Identity,
            title: "Identity",
            body: Some("ignored".into()),
            rows: Vec::new(),
        };
        assert_eq!(panel.text_display(), None);
    }

    #[test]
    fn release_page_structural_zones_match_across_surfaces() {
        let feed = feed_view();
        let discover = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();
        let library = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).page();

        assert_eq!(discover.hero.kind, library.hero.kind);
        assert_eq!(discover.hero.artwork, library.hero.artwork);
        assert_eq!(discover.hero.title, library.hero.title);
        assert_eq!(discover.hero.supporting_line, library.hero.supporting_line);
        assert_eq!(discover.identity_actions, library.identity_actions);
        assert_eq!(discover.summary_facts, library.summary_facts);
        assert_eq!(
            discover
                .panels
                .iter()
                .map(|panel| panel.kind)
                .collect::<Vec<_>>(),
            library
                .panels
                .iter()
                .map(|panel| panel.kind)
                .collect::<Vec<_>>()
        );
        assert_eq!(discover.tracks.summary(), library.tracks.summary());
    }

    #[test]
    fn identity_actions_include_website_nostr_and_rss() {
        let feed = feed_view();
        let actions =
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).identity_actions();

        assert_eq!(actions.len(), 4);
        assert_eq!(actions[0].kind, EntityActionKind::OpenWebsite);
        assert_eq!(actions[1].kind, EntityActionKind::CopyNostr);
        assert_eq!(actions[2].kind, EntityActionKind::OpenRss);
        assert_eq!(actions[3].kind, EntityActionKind::OpenMusicIndex);
        assert_eq!(
            actions[3].payload.as_deref(),
            Some("https://musicindex.org/#feed=feed-guid")
        );
        assert!(actions.iter().all(|action| action.enabled));
    }

    #[test]
    fn release_without_index_guid_projects_not_in_index_yet() {
        let mut feed = feed_view();
        feed.id = Some(FeedRef::LocalFeedId(1));
        feed.feed_guid = None;
        let action = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library)
            .identity_actions()
            .pop()
            .expect("the release has an unavailable MusicIndex action");
        assert_eq!(action.kind, EntityActionKind::MusicIndexUnavailable);
        assert_eq!(action.label, "Not in the index yet");
    }

    #[test]
    fn identity_action_display_projects_id_kind_and_payload() {
        let feed = feed_view();
        let actions =
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).identity_actions();

        assert_eq!(
            actions
                .iter()
                .filter_map(|action| action.identity_display("library-feed"))
                .collect::<Vec<_>>(),
            vec![
                IdentityActionDisplay {
                    id: "library-feed-website:https://example.test".to_string(),
                    kind: IdentityActionDisplayKind::Website,
                    payload: "https://example.test".to_string(),
                    a11y_label: IdentityActionDisplayKind::Website
                        .default_a11y_label()
                        .to_string(),
                    label: "Website".to_string(),
                    tooltip: None,
                },
                IdentityActionDisplay {
                    id: "library-feed-nostr:npub1artist".to_string(),
                    kind: IdentityActionDisplayKind::Nostr,
                    payload: "npub1artist".to_string(),
                    a11y_label: IdentityActionDisplayKind::Nostr
                        .default_a11y_label()
                        .to_string(),
                    label: "Copy Nostr".to_string(),
                    tooltip: None,
                },
                IdentityActionDisplay {
                    id: "library-feed-rss:https://feeds.example.test/rss.xml".to_string(),
                    kind: IdentityActionDisplayKind::Rss,
                    payload: "https://feeds.example.test/rss.xml".to_string(),
                    a11y_label: IdentityActionDisplayKind::Rss
                        .default_a11y_label()
                        .to_string(),
                    label: "RSS".to_string(),
                    tooltip: None,
                },
                IdentityActionDisplay {
                    id: "library-feed-musicindex:https://musicindex.org/#feed=feed-guid"
                        .to_string(),
                    kind: IdentityActionDisplayKind::MusicIndex,
                    payload: "https://musicindex.org/#feed=feed-guid".to_string(),
                    a11y_label: "Open on musicindex.org".to_string(),
                    label: "Open on musicindex.org".to_string(),
                    tooltip: None,
                },
            ]
        );

        let download = EntityActionVm::new(
            EntityActionKind::Download,
            EntityActionTarget::Feed(FeedRef::Musicindex("feed-guid".into())),
            "Download",
            EntityActionTone::Primary,
        )
        .with_payload("https://example.test/audio.mp3");
        assert_eq!(download.identity_display("library-feed"), None);
        assert_eq!(
            actions[0]
                .clone()
                .disabled()
                .identity_display("library-feed"),
            actions[0].identity_display("library-feed")
        );
    }

    #[test]
    fn entity_action_vm_carries_identity_payload() {
        let feed = feed_view();
        let projection = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover);
        let identity_actions = projection.identity_actions();

        assert_eq!(
            identity_actions
                .iter()
                .map(|action| (action.kind.clone(), action.payload.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                (EntityActionKind::OpenWebsite, Some("https://example.test")),
                (EntityActionKind::CopyNostr, Some("npub1artist")),
                (
                    EntityActionKind::OpenRss,
                    Some("https://feeds.example.test/rss.xml")
                ),
                (
                    EntityActionKind::OpenMusicIndex,
                    Some("https://musicindex.org/#feed=feed-guid")
                ),
            ]
        );
    }

    #[test]
    fn identity_actions_are_shared_across_surface_contexts() {
        let feed = feed_view();
        let discover_actions =
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).identity_actions();
        let library_actions =
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).identity_actions();

        assert_eq!(discover_actions, library_actions);
    }

    /// ADR 0084 Decision 1 (amended 2026-10-17, task 014): two releases
    /// of one origin get two scroll ids, so their pages do not share one
    /// scroll position.
    #[test]
    fn adr_0084_scrollbars_release_pages_get_one_scroll_id_each() {
        let mut first = feed_view();
        first.feed_guid = Some("guid-first".to_string());
        let mut second = feed_view();
        second.feed_guid = Some("guid-second".to_string());

        let first_key = ReleaseDetailVm::new(&first, EntitySurfaceContext::Library)
            .page()
            .detail_scroll_key;
        let second_key = ReleaseDetailVm::new(&second, EntitySurfaceContext::Library)
            .page()
            .detail_scroll_key;

        assert_ne!(first_key, second_key);
        assert_eq!(first_key, "album-detail-scroll:guid-first");
    }

    #[test]
    fn release_detail_page_projects_identity_action_prefix_by_context() {
        let feed = feed_view();

        let discover = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).page();
        let library = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).page();

        assert_eq!(discover.identity_action_prefix, "discover-feed");
        assert_eq!(library.identity_action_prefix, "library-feed");
        assert_eq!(discover.detail_scroll_id, "discover-feed-detail");
        assert_eq!(library.detail_scroll_id, "album-detail-scroll");
        assert_eq!(
            discover.identity_actions[0]
                .identity_display(discover.identity_action_prefix)
                .expect("discover website identity display")
                .id,
            "discover-feed-website:https://example.test"
        );
        assert_eq!(
            library.identity_actions[0]
                .identity_display(library.identity_action_prefix)
                .expect("library website identity display")
                .id,
            "library-feed-website:https://example.test"
        );
    }

    #[test]
    fn contributor_panel_display_projects_surface_chrome() {
        let feed = feed_view();

        assert_eq!(
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).contributor_panel_display(),
            ContributorPanelDisplay {
                id: "library-contributors",
                title: "Contributors",
            }
        );
        assert_eq!(
            ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).contributor_panel_display(),
            ContributorPanelDisplay {
                id: "discover-contributors",
                title: "Contributors",
            }
        );
    }

    #[test]
    fn contributor_list_groups_roles_by_person() {
        let feed = feed_view();
        let people = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover)
            .contributors()
            .people();

        assert_eq!(people.len(), 2);
        assert_eq!(people[0].name(), "Alice");
        assert_eq!(people[0].roles(), vec!["vocals".to_string()]);
        assert_eq!(people[0].row_id(), "contributor:Alice");
        assert_eq!(
            people[0].row_display(),
            ContributorPersonRowDisplay {
                id: "contributor:Alice".to_string(),
                name: "Alice".to_string(),
                href: Some("https://example.test/alice".to_string()),
            }
        );
        assert_eq!(
            people[0].role_rows(),
            vec![ContributorRoleRowVm {
                id: "contributor-role:Alice:vocals:Band".to_string(),
                label: "- vocals".to_string(),
            }]
        );
        let alice = people[0]
            .primary()
            .expect("person group should expose a primary contributor");
        assert_eq!(alice.href(), Some("https://example.test/alice"));
        assert_eq!(alice.image_url(), Some("https://example.test/alice.jpg"));
        assert_eq!(alice.nostr_npub(), Some("npub1alice"));
        assert_eq!(people[1].name(), "Bob");
        assert_eq!(people[1].roles(), vec!["drums".to_string()]);
    }

    #[test]
    fn contributor_identity_actions_project_ids_kinds_and_targets() {
        let feed = feed_view();
        let alice = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover)
            .contributors()
            .people()
            .into_iter()
            .next()
            .and_then(|person| person.primary().cloned())
            .expect("person group should expose a primary contributor");

        assert_eq!(
            alice.identity_actions(),
            vec![
                ContributorIdentityActionDisplay {
                    id: "contributor-website:Alice (vocals):https://example.test/alice".to_string(),
                    kind: ContributorIdentityActionKind::Website,
                    target: "https://example.test/alice".to_string(),
                    a11y_label: ContributorIdentityActionKind::Website
                        .default_a11y_label()
                        .to_string(),
                },
                ContributorIdentityActionDisplay {
                    id: "contributor-nostr:Alice (vocals):npub1alice".to_string(),
                    kind: ContributorIdentityActionKind::Nostr,
                    target: "npub1alice".to_string(),
                    a11y_label: ContributorIdentityActionKind::Nostr
                        .default_a11y_label()
                        .to_string(),
                },
            ]
        );
        let library_alice = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library)
            .contributors()
            .people()
            .into_iter()
            .next()
            .and_then(|person| person.primary().cloned())
            .expect("person group should expose a primary contributor");
        assert_eq!(
            library_alice
                .identity_actions()
                .into_iter()
                .map(|action| action.id)
                .collect::<Vec<_>>(),
            vec![
                "library-contributor-website:Alice (vocals):https://example.test/alice".to_string(),
                "library-contributor-nostr:Alice (vocals):npub1alice".to_string(),
            ]
        );
    }

    #[test]
    fn contributor_identity_actions_omit_absent_targets() {
        let contributor = ContributorView {
            name: Some("Alice".into()),
            role: Some("vocals".into()),
            ..ContributorView::default()
        };
        let vm = ContributorRowVm::new(&contributor, EntitySurfaceContext::Discover);

        assert!(vm.identity_actions().is_empty());
    }

    #[test]
    fn contributor_list_combines_multiple_roles_for_same_person() {
        let contributors = [
            ContributorView {
                name: Some("Alice".into()),
                role: Some("vocals".into()),
                ..ContributorView::default()
            },
            ContributorView {
                name: Some("Alice".into()),
                role: Some("producer".into()),
                ..ContributorView::default()
            },
            ContributorView {
                name: Some("Alice".into()),
                role: Some("vocals".into()),
                ..ContributorView::default()
            },
        ];
        let people = ContributorListVm::new(&contributors, EntitySurfaceContext::Discover).people();

        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name(), "Alice");
        assert_eq!(
            people[0].roles(),
            vec!["vocals".to_string(), "Producer".to_string()]
        );
    }

    /// Musicindex ADR 0162 R-LANG-10 items 2 and 4: the shown role is the name
    /// of the list, and each id keeps the feed role.
    #[test]
    fn adr_0162_r_lang_10_a_shown_role_does_not_change_an_id() {
        let credit = |role: &str| ContributorView {
            name: Some("Alice".into()),
            role: Some(role.into()),
            group_name: Some("music".into()),
            href: Some("https://example.test/alice".into()),
            ..ContributorView::default()
        };
        let contributors = [credit("vocalist"), credit("Vocalist"), credit("Guitar")];
        let people = ContributorListVm::new(&contributors, EntitySurfaceContext::Discover).people();

        assert_eq!(
            people[0].role_rows(),
            vec![
                ContributorRoleRowVm {
                    id: "contributor-role:Alice:vocalist:music".to_owned(),
                    label: "- Vocalist".to_owned(),
                },
                ContributorRoleRowVm {
                    id: "contributor-role:Alice:Guitar:music".to_owned(),
                    label: "- Guitar".to_owned(),
                },
            ]
        );
        let primary = people[0].primary().expect("Alice has a credit");
        assert_eq!(primary.full_label(), "Alice (Vocalist)");
        assert_eq!(
            primary.identity_actions()[0].id,
            "contributor-website:Alice (vocalist):https://example.test/alice"
        );
    }

    #[test]
    fn track_list_summary_rolls_up_count_and_duration() {
        let feed = feed_view();
        let track_list = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Discover).track_list();

        assert_eq!(track_list.summary(), "2 total · 3 min");
    }

    #[test]
    fn track_action_state_projects_busy_and_disabled_membership_actions() {
        let target = EntityActionTarget::Track(TrackRef::Musicindex("track-1".into()));
        let remote_unavailable = TrackActionState::new(TrackMembershipState::RemoteOnly)
            .with_download_available(false)
            .primary_action(target.clone());

        assert_eq!(remote_unavailable.kind, EntityActionKind::Download);
        assert_eq!(remote_unavailable.label, "Download");
        assert!(!remote_unavailable.enabled);

        let downloading =
            TrackActionState::new(TrackMembershipState::Downloading).primary_action(target.clone());
        assert_eq!(downloading.kind, EntityActionKind::Download);
        assert_eq!(downloading.label, "Downloading...");
        assert!(!downloading.enabled);

        let queued =
            TrackActionState::new(TrackMembershipState::Queued).primary_action(target.clone());
        assert_eq!(queued.kind, EntityActionKind::Download);
        assert_eq!(queued.label, "Queued");
        assert!(!queued.enabled);

        let removing = TrackActionState::new(TrackMembershipState::Removing).primary_action(target);
        assert_eq!(removing.kind, EntityActionKind::Remove);
        assert_eq!(removing.label, "Removing...");
        assert_eq!(removing.tone, EntityActionTone::DestructiveQuiet);
        assert!(!removing.enabled);
    }

    #[test]
    fn track_metadata_action_state_projects_compare_and_musicbrainz_actions() {
        let target = EntityActionTarget::Track(TrackRef::Musicindex("track-1".into()));
        let state = TrackMetadataActionState::new(
            EntitySurfaceContext::Library,
            MetadataPanelState::Hidden,
            MetadataPanelState::Loading,
            true,
        );
        let compare = state
            .compare_action(target.clone())
            .expect("compare action should render for local files");
        let musicbrainz = state
            .musicbrainz_action(target.clone())
            .expect("musicbrainz action should render for local files");
        let loaded = TrackMetadataActionState::new(
            EntitySurfaceContext::Library,
            MetadataPanelState::Loaded,
            MetadataPanelState::Loaded,
            true,
        )
        .actions(target.clone());

        assert_eq!(compare.kind, EntityActionKind::CompareMetadata);
        assert_eq!(compare.label, "Compare ID3");
        assert!(compare.enabled);
        assert_eq!(musicbrainz.kind, EntityActionKind::OpenMusicBrainz);
        assert_eq!(musicbrainz.label, "Searching MusicBrainz...");
        assert!(!musicbrainz.enabled);
        assert_eq!(loaded[0].label, "Hide Compare");
        assert_eq!(loaded[1].label, "Hide MusicBrainz");
    }

    #[test]
    fn track_metadata_action_state_projects_loading_and_staged_id3_display() {
        assert_eq!(
            TrackMetadataActionState::compare_panel_loading_message(),
            "Reading embedded metadata..."
        );
        assert_eq!(
            TrackMetadataActionState::musicbrainz_panel_loading_message(),
            "Searching MusicBrainz..."
        );

        let state = TrackMetadataActionState::new(
            EntitySurfaceContext::Library,
            MetadataPanelState::Hidden,
            MetadataPanelState::Hidden,
            true,
        );
        assert_eq!(state.staged_id3_edits_display(0, false, None), None);
        assert_eq!(
            state.staged_id3_edits_display(2, false, Some("TIT2")),
            Some(StagedId3EditsDisplay {
                action_row_a11y_label: "Metadata edit actions",
                message: ActionStatusMessageDisplay::neutral("2 staged tag edits"),
                apply_label: "Apply tags (2)".into(),
                apply_enabled: false,
                apply_busy: false,
                conflict_message: Some(ActionStatusMessageDisplay::danger(
                    "Duplicate target: TIT2",
                    ActionStatusMessageWidth::Conflict,
                )),
                discard_label: "Discard staged",
                show_discard: true,
            })
        );
        assert_eq!(
            state.staged_id3_edits_display(1, true, None),
            Some(StagedId3EditsDisplay {
                action_row_a11y_label: "Metadata edit actions",
                message: ActionStatusMessageDisplay::neutral("1 staged tag edit"),
                apply_label: "Applying tags…".into(),
                apply_enabled: false,
                apply_busy: true,
                conflict_message: None,
                discard_label: "Discard staged",
                show_discard: false,
            })
        );
    }

    /// musicindex ADR 0064 R-ACT-8: "Discard staged" is the leftmost button
    /// of the staged edit row, and Apply is the rightmost button.
    #[test]
    fn adr_0064_r_act_8_staged_edit_row_puts_discard_first() {
        use crate::view_models::button_row::{adr_0064_violation, ButtonRowRole};

        let roles: Vec<ButtonRowRole> = StagedId3EditsDisplay::ROW_ORDER
            .iter()
            .map(|action| match action {
                StagedId3EditAction::Discard => ButtonRowRole::Destructive,
                StagedId3EditAction::Apply => ButtonRowRole::Safe,
            })
            .collect();
        if let Some(violation) = adr_0064_violation(&roles) {
            panic!("{violation} Change `StagedId3EditsDisplay::ROW_ORDER`.");
        }
    }

    #[test]
    fn track_metadata_action_state_projects_file_actions_and_id3_errors() {
        assert_eq!(
            TrackMetadataActionState::file_actions_display(),
            MetadataFileActionsDisplay {
                reread_label: "Re-read",
                redownload_label: "Re-download",
            }
        );
        assert_eq!(
            TrackMetadataActionState::duplicate_id3_target_message(&["TIT2".into()]),
            "Resolve duplicate ID3 target: TIT2"
        );
        assert_eq!(
            TrackMetadataActionState::duplicate_id3_target_message(&["TIT2".into(), "TPE1".into()]),
            "Resolve duplicate ID3 targets: TIT2; TPE1"
        );
        assert_eq!(
            TrackMetadataActionState::id3_apply_error_message("offline"),
            "Error applying ID3 edits: offline"
        );
        assert_eq!(
            TrackMetadataActionState::id3_apply_error_display("Error applying ID3 edits: offline"),
            ActionStatusMessageDisplay::danger(
                "Error applying ID3 edits: offline",
                ActionStatusMessageWidth::Action,
            )
        );
    }

    #[test]
    fn track_metadata_action_state_projects_panel_visibility_and_local_file_gate() {
        let target = EntityActionTarget::Track(TrackRef::Musicindex("track-1".into()));
        let no_file = TrackMetadataActionState::new(
            EntitySurfaceContext::Library,
            MetadataPanelState::Loaded,
            MetadataPanelState::Loaded,
            false,
        );
        let hidden = TrackMetadataActionState::new(
            EntitySurfaceContext::Library,
            MetadataPanelState::Hidden,
            MetadataPanelState::Hidden,
            true,
        );

        let disabled_compare = no_file
            .compare_action(target.clone())
            .expect("library compare action should render disabled without a local file");
        let disabled_musicbrainz = no_file
            .musicbrainz_action(target)
            .expect("library musicbrainz action should render disabled without a local file");
        assert_eq!(disabled_compare.label, "Compare ID3");
        assert!(!disabled_compare.enabled);
        assert_eq!(disabled_musicbrainz.label, "MusicBrainz");
        assert!(!disabled_musicbrainz.enabled);
        assert!(no_file.show_compare_panel());
        assert!(no_file.show_musicbrainz_panel());
        assert!(!hidden.show_compare_panel());
        assert!(!hidden.show_musicbrainz_panel());
    }

    #[test]
    fn track_metadata_action_state_hides_compare_and_musicbrainz_actions_in_discover() {
        let target = EntityActionTarget::Track(TrackRef::Musicindex("track-1".into()));
        let state = TrackMetadataActionState::new(
            EntitySurfaceContext::Discover,
            MetadataPanelState::Hidden,
            MetadataPanelState::Hidden,
            true,
        );

        assert!(state.compare_action(target.clone()).is_none());
        assert!(state.musicbrainz_action(target.clone()).is_none());
        assert!(state.actions(target).is_empty());
    }

    #[test]
    fn empty_identity_has_no_actions() {
        let identity = EntityIdentityLinks::default();
        let vm = IdentityLinksVm::new(&identity);

        assert!(!vm.has_any());
        assert!(vm
            .actions(&EntityActionTarget::Contributor("Alice".into()))
            .is_empty());
    }

    #[test]
    fn entity_action_a11y_label_defaults_to_visible_label() {
        let action = EntityActionVm::new(
            EntityActionKind::Remove,
            EntityActionTarget::Feed(FeedRef::LocalFeedId(7)),
            "Remove Feed",
            EntityActionTone::DestructiveQuiet,
        );

        assert_eq!(action.a11y_label(), "Remove Feed");
    }

    fn named_feed(feed_guid: &str, title: Option<&str>, confirmed: bool) -> NamedFeed {
        NamedFeed {
            feed_guid: feed_guid.to_owned(),
            title: title.map(str::to_owned),
            position: Some(0),
            role: None,
            role_agreement: None,
            feed_rel: None,
            album_rel: None,
            confirmed,
            image_url: None,
        }
    }

    /// R85-3-14 (carries R83-53, ADR 0077 packet 004): with a confirmed
    /// artist feed, the artist link opens its page, with no note.
    #[test]
    fn adr_0085_named_feeds_release_artist_link_opens_a_confirmed_artist_feed() {
        let mut feed = feed_view();
        feed.named_feeds = vec![NamedFeed {
            role: Some("artist".to_owned()),
            role_agreement: Some("both".to_owned()),
            confirmed: true,
            ..named_feed("publisher-guid", None, true)
        }];
        feed.publisher_text = Some("Wavlake".into());

        let links = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).name_links();

        assert_eq!(
            links,
            vec![AlbumNameLinkVm {
                label: "Artist".into(),
                a11y_label: "Open the artist page of Artist".into(),
                note: None,
                target: AlbumNameLinkTarget::Publisher("publisher-guid".into()),
            }]
        );
    }

    #[test]
    fn adr_0126_release_keeps_the_credit_and_lists_each_artist_page() {
        let mut feed = feed_view();
        feed.artist = Some("A & B".to_owned());
        feed.named_feeds = vec![
            NamedFeed {
                role: Some("label".to_owned()),
                role_agreement: Some("both".to_owned()),
                ..named_feed("label-guid", Some("Label A"), true)
            },
            named_feed("b-guid", Some("B"), true),
            NamedFeed {
                role: Some("artist, producer".to_owned()),
                role_agreement: Some("both".to_owned()),
                ..named_feed("a-guid", Some("A"), true)
            },
        ];

        let vm = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library);
        assert!(vm.name_links().is_empty());
        assert_eq!(vm.hero().display().artist_credit.as_deref(), Some("A & B"));
        let rows = vm.named_feed_rows();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].label, "Artist");
        assert_eq!(rows[0].value, "B");
        assert_eq!(rows[0].detail.as_deref(), Some("role from the release"));
        assert_eq!(
            rows[0].target,
            AlbumNameLinkTarget::Publisher("b-guid".to_owned())
        );
        assert_eq!(rows[1].label, "Artist");
        assert_eq!(rows[1].value, "A");
        assert_eq!(rows[1].detail, None);
        assert_eq!(
            rows[1].target,
            AlbumNameLinkTarget::Publisher("a-guid".to_owned())
        );
        assert_eq!(rows[2].label, "Label");
    }

    /// R85-3-14: with an unverified artist feed, the artist link gives the
    /// note "Artist · role from the release".
    #[test]
    fn adr_0085_named_feeds_release_artist_link_notes_an_unverified_artist_feed() {
        let mut feed = feed_view();
        feed.named_feeds = vec![named_feed("publisher-guid", None, true)];

        let links = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).name_links();

        assert_eq!(links.len(), 1);
        assert_eq!(
            links[0].note.as_deref(),
            Some("Artist \u{b7} role from the release")
        );
        assert_eq!(
            links[0].a11y_label,
            "Open the artist page of Artist, role from the release"
        );
        assert_eq!(
            links[0].target,
            AlbumNameLinkTarget::Publisher("publisher-guid".into())
        );
    }

    /// R85-3-14: a release with no artist feed opens the name level, as
    /// before ADR 0085.
    #[test]
    fn adr_0085_named_feeds_release_artist_link_opens_the_name_level_with_no_artist_feed() {
        let feed = feed_view();
        assert!(feed.named_feeds.is_empty());

        let links = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).name_links();

        assert_eq!(
            links,
            vec![AlbumNameLinkVm {
                label: "Artist".into(),
                a11y_label: "Open the artist Artist".into(),
                note: None,
                target: AlbumNameLinkTarget::Artist("Artist".into()),
            }]
        );
    }

    /// R17-14 (ADR 0084 Decision 7, packet 017): the artist name link of a
    /// release with no artist feed opens the name level page of the key of
    /// its text, or the feed page of the one feed that the name matches.
    #[test]
    fn adr_0084_name_level_r17_14_release_name_link_destination() {
        use crate::view_models::artist_identity::{
            name_feed_matches, ArtistNameDestination, ArtistNameKey, NameFeedEntry, NameFeedMatches,
        };

        let feed = feed_view();
        let links = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).name_links();
        let AlbumNameLinkTarget::Artist(text) = &links[0].target else {
            panic!("a release with no artist feed links its artist text");
        };
        assert_eq!(
            NameFeedMatches::default().destination(ArtistNameKey::from_text(text)),
            ArtistNameDestination::NameLevel(ArtistNameKey::new("artist", "Artist"))
        );
        let matches = name_feed_matches([NameFeedEntry {
            feed_guid: "artist-guid".to_owned(),
            title: Some("ARTIST".to_owned()),
            keys: ["artist".to_owned()].into_iter().collect(),
        }]);
        assert_eq!(
            matches.destination(ArtistNameKey::from_text(text)),
            ArtistNameDestination::FeedPage("artist-guid".to_owned())
        );
    }

    /// R83-53: an album without an artist name has no artist link.
    #[test]
    fn adr_0083_album_name_links_skip_missing_names() {
        let mut feed = feed_view();
        feed.artist = None;
        assert!(feed.named_feeds.is_empty());

        let links = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).name_links();

        assert!(links.is_empty());
    }

    /// R85-3-12: an agreed `label` link gives the role row "Label: Sir
    /// Libre Records" with an open action. An artist feed with agreed
    /// `artist, producer` gives no role row.
    #[test]
    fn adr_0085_named_feeds_role_row_names_the_agreed_role() {
        let mut feed = feed_view();
        feed.named_feeds = vec![
            NamedFeed {
                role: Some("artist, producer".to_owned()),
                role_agreement: Some("both".to_owned()),
                confirmed: true,
                ..named_feed("artist-guid", Some("HeyCitizen"), true)
            },
            NamedFeed {
                role: Some("label".to_owned()),
                role_agreement: Some("both".to_owned()),
                confirmed: false,
                ..named_feed("label-guid", Some("Sir Libre Records"), false)
            },
        ];

        let rows = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).named_feed_rows();

        assert_eq!(rows.len(), 1, "the artist feed itself gives no role row");
        assert_eq!(rows[0].label, "Label");
        assert_eq!(rows[0].value, "Sir Libre Records");
        assert_eq!(rows[0].display_text(), "Label: Sir Libre Records");
        assert_eq!(rows[0].detail, None);
        assert_eq!(
            rows[0].target,
            AlbumNameLinkTarget::Publisher("label-guid".into())
        );
    }

    /// ADR 0085 Decision 7 and musicindex ADR 0097 R-ROLE-3: the role row
    /// leaves out a word that is not known and keeps the sequence of ADR 0097
    /// R-ROLE-1. A link with no known role gives an "Also named" row.
    #[test]
    fn adr_0085_decision_7_role_row_ignores_unknown_role_words() {
        let mut feed = feed_view();
        feed.named_feeds = vec![
            NamedFeed {
                role: Some("producer, recordLabel, LABEL".to_owned()),
                role_agreement: Some("both".to_owned()),
                confirmed: true,
                ..named_feed("label-guid", Some("Sir Libre Records"), true)
            },
            NamedFeed {
                role: Some("recordLabel".to_owned()),
                role_agreement: Some("both".to_owned()),
                confirmed: true,
                ..named_feed("other-guid", Some("Other Feed"), true)
            },
        ];

        let rows = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).named_feed_rows();

        assert_eq!(rows[0].label, "Label and producer");
        assert_eq!(rows[1].label, "Also named");
    }

    /// ADR 0126 Decision 11.6: a conflict row states the disagreement. A
    /// link with no stated agreement gives an "Also named" row.
    #[test]
    fn adr_0085_named_feeds_role_rows_for_conflict_and_also_named() {
        let mut feed = feed_view();
        feed.named_feeds = vec![
            NamedFeed {
                confirmed: true,
                ..named_feed("artist-guid", Some("HeyCitizen"), true)
            },
            NamedFeed {
                role: Some("label".to_owned()),
                role_agreement: Some("conflict".to_owned()),
                feed_rel: Some("label".to_owned()),
                album_rel: Some("recordLabel".to_owned()),
                confirmed: false,
                ..named_feed("conflict-guid", Some("Sir Libre Records"), false)
            },
            NamedFeed {
                role: None,
                role_agreement: None,
                confirmed: false,
                ..named_feed("quiet-guid", Some("Quiet Feed"), false)
            },
        ];

        let rows = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library).named_feed_rows();

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label, "Disagrees on the role");
        assert_eq!(rows[0].value, "Sir Libre Records");
        assert_eq!(
            rows[0].detail.as_deref(),
            Some("Sir Libre Records: label \u{b7} the album: rel=\"recordLabel\" \u{b7} the link does not count"),
            "musicindex ADR 0097 R-ROLE-5 item 4: an unknown word shows as RSS text"
        );
        assert_eq!(rows[1].label, "Also named");
        assert_eq!(rows[1].value, "Quiet Feed");
        assert_eq!(rows[1].detail, None);
    }

    #[test]
    fn adr_0126_one_side_named_feed_keeps_stated_sides() {
        let feed = NamedFeed {
            role_agreement: Some("one_side".to_owned()),
            album_rel: Some("label".to_owned()),
            ..named_feed("one-side", Some("One Side"), false)
        };
        let row = ReleaseDetailVm::named_feed_row(&feed);
        assert_eq!(row.label, "Role from the release");
        assert_eq!(
            row.detail.as_deref(),
            Some("The album: label \u{b7} One Side: no role")
        );
    }

    /// R85-3-15: no release name link and no named feed row has the label
    /// "Publisher" or an accessibility label with the word "publisher".
    #[test]
    fn adr_0085_named_feeds_release_rows_never_say_publisher() {
        let mut feed = feed_view();
        feed.named_feeds = vec![
            named_feed("artist-guid", Some("HeyCitizen"), true),
            NamedFeed {
                role: Some("label".to_owned()),
                role_agreement: Some("both".to_owned()),
                confirmed: false,
                ..named_feed("label-guid", Some("Sir Libre Records"), false)
            },
        ];

        let vm = ReleaseDetailVm::new(&feed, EntitySurfaceContext::Library);
        for link in vm.name_links() {
            assert_ne!(link.label, "Publisher");
            assert!(!link.a11y_label.to_lowercase().contains("publisher"));
        }
        for row in vm.named_feed_rows() {
            assert_ne!(row.label, "Publisher");
            assert!(!row.a11y_label.to_lowercase().contains("publisher"));
        }
    }
}

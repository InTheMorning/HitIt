//! Feed page view model (ADR 0077 Task 003, ADR 0082, ADR 0077 Task 007,
//! ADR 0085 Decisions 2 to 4 and 6 to 7).
//!
//! The Index feed page query and the Library feed page query, in
//! `src/application/queries`, each build one [`PublisherPageFacts`] value
//! from their own data. This module turns that value into the
//! confirmation level of ADR 0085 Decision 2, the sections of Decision 3,
//! the frame title of Decision 7, the header roles of ADR 0082 Decision 4,
//! the shared release entries of Decision 5, the title, and the
//! confirmed and unconfirmed artist counts. No renderer computes these
//! facts. [`PublisherPageVm`] computes each one, and
//! `src/ui/shells/publisher.rs` composes a screen from it.
//!
//! The type keeps the name `PublisherPageVm`: ADR 0085 Decision 1 bars the
//! word "publisher" from interface text, not from a code identifier.

#![warn(clippy::pedantic)]

use crate::api::{AlbumNamesAs, PublisherLinkResolution, RoleAgreement};
use crate::localization::{self, label, message, Value};
use crate::view_models::artist_identity::ArtistNameKey;
use crate::view_models::collection_art::{CollectionArtVm, CollectionKind};
use crate::view_models::header_glow::{GlowEntity, HeaderGlowVm};
use crate::view_models::list_page::ListView;
use crate::view_models::list_selection::RowSelectionVm;
use crate::view_models::name_level_page::{
    name_level_rows, NameLevelIndexState, NameLevelLibraryRelease, ReleaseListStatus,
};
use crate::view_models::release_download_state::ReleaseDownloadStateVm;
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::release_page::{podroll_heading, PodrollRowVm, PodrollSectionVm};
use crate::view_models::release_row_actions::ReleaseRowMenuVm;
use crate::view_models::release_section_order::ReleaseSectionControlsVm;
use crate::view_models::role_words::{
    known_roles, rel_known_roles, role_list_text, stated_sides_text, type_label, KnownRole,
};
use crate::view_models::workspace::ReleaseKey;
use crate::views::FundingLink;
use std::collections::{BTreeMap, BTreeSet};

/// The route that opened a feed page (ADR 0077 packet 004). This value
/// selects which query built the facts, and the loading message. It
/// decides no section, no level and no action availability: those come
/// from [`PublisherPageVm`] alone, the same for each context (ADR 0085
/// Decision 4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PublisherPageContext {
    /// Reached from the Library.
    Library,
    /// Reached from the Index.
    Index,
}

/// One album row on a feed page, gathered by the owning query.
///
/// On the Index feed page, every fact comes from the `remote_*` summary
/// fields of one `publisher_to_music` entry (Stophammer ADR 0059, ADR 0069
/// §3a). On the Library feed page, a Library album's fact set comes from
/// the stored local feed row instead, so `artist` and `artist_source` stay
/// `None` there: the app stores no `remote_release_artist` value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PublisherPageAlbumFact {
    /// The album feed's own GUID.
    pub(crate) feed_guid: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) image_url: Option<String>,
    pub(crate) artist: Option<String>,
    pub(crate) artist_source: Option<String>,
    /// The role set of this link, sorted and joined by `", "`.
    pub(crate) role: Option<String>,
    /// `true` when the album names this feed (ADR 0077 Decision 2).
    pub(crate) music_names_publisher: Option<bool>,
    /// `true` when this feed lists this album.
    pub(crate) publisher_lists_music: Option<bool>,
    pub(crate) publisher_link_resolution: Option<PublisherLinkResolution>,
    /// The raw `rel` this feed's item stated for this album.
    pub(crate) publisher_rel: Option<String>,
    /// The raw `rel` the album feed item stated for this feed.
    pub(crate) music_rel: Option<String>,
    /// How this album names this feed (ADR 0082 Decision 2).
    pub(crate) album_names_as: Option<AlbumNamesAs>,
    /// Whether the two feeds agree on `role` (ADR 0082 Decision 2).
    pub(crate) role_agreement: Option<RoleAgreement>,
    /// `true` when this album's own feed is in the Library.
    pub(crate) in_library: bool,
    /// The rank of this feed in the named-feed sequence of the album, from
    /// 1 (ADR 0085 Decision 6, Stophammer `album_names_rank`). `None` when
    /// `album_names_as` is null, or when the rank is not known.
    pub(crate) named_rank: Option<i64>,
    /// The track count of the album's own feed (Stophammer
    /// `remote_episode_count`, an Index row; the Library track count, a
    /// Library row). `None` only when neither side states it.
    pub(crate) track_count: Option<i64>,
    /// `true` when the two feeds name each other (ADR 0085 Decision 2).
    pub(crate) two_way_validated: Option<bool>,
    /// The newest item publish date of the album feed, as a Unix time. A
    /// Library row has it when a stored track states a date. An Index row has
    /// none, because the response gives no date (musicindex ADR 0053 R-LIST-9
    /// item 1).
    pub(crate) newest_date: Option<i64>,
}

/// The raw facts one feed page query gathers. [`PublisherPageVm`] turns
/// these into the page's display facts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PublisherPageFacts {
    /// The feed's own GUID (ADR 0077 Decision 1). The page identity, and
    /// the fallback title text.
    pub(crate) publisher_feed_guid: String,
    /// The feed's own `<title>`.
    pub(crate) feed_title: Option<String>,
    /// The feed's own channel image (ADR 0085 Decision 7 design, Required
    /// Change 7). The Index path reads `api::Feed::image_url`. The Library
    /// path reads the stored image of the feed when the Library holds the
    /// feed, else this value.
    pub(crate) feed_image_url: Option<String>,
    /// Funding links stated by this feed's Index facts.
    pub(crate) funding_links: Vec<FundingLink>,
    /// Recommended feeds from the Index response.
    pub(crate) podroll_rows: Vec<PodrollRowVm>,
    /// `confirmed_release_artist_count` of this feed: the distinct artists
    /// of the albums that name this feed and that this feed also lists
    /// (Stophammer ADR 0061, ADR 0077 Task 007). `MusicIndex` derives it.
    pub(crate) confirmed_release_artist_count: Option<i64>,
    pub(crate) confirmed_release_artists: Vec<String>,
    /// `unconfirmed_release_artist_count` of this feed: the distinct
    /// artists of the albums that this feed lists but that do not name it
    /// (Stophammer ADR 0061, ADR 0077 Task 007). `MusicIndex` derives it.
    pub(crate) unconfirmed_release_artist_count: Option<i64>,
    pub(crate) unconfirmed_release_artists: Vec<String>,
    pub(crate) albums: Vec<PublisherPageAlbumFact>,
    /// The playlists that this feed lists (musicindex ADR 0081 R-CURATOR-3).
    /// Each one comes from a row with the direction `publisher_to_playlist`
    /// (Stophammer ADR 0102 §1). A node without `playlist_links` gives no
    /// such row, so the list is then empty.
    pub(crate) playlists: Vec<PublisherPageAlbumFact>,
    /// Each other feed that shares a confirmed album with this feed (ADR
    /// 0082 Decision 5). Empty when the response names none.
    pub(crate) co_credited_feeds: Vec<CoCreditedFeedFact>,
    /// R3-02a: the reason the request for the albums that are not in the
    /// Library failed. `None` when that request has not failed. The
    /// Library rows stay present either way.
    pub(crate) other_albums_failure: Option<String>,
}

/// One entry of the shared releases section (ADR 0082 Decision 5): another feed
/// that shares a confirmed album with the feed this page describes. The
/// owning query builds one of these from each `co_credited_feeds` item of
/// the response.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CoCreditedFeedFact {
    /// The co-credited feed's own GUID. An entry with no GUID has no page
    /// to open, so [`PublisherPageVm::shares_albums_with`] drops it.
    pub(crate) feed_guid: Option<String>,
    /// The co-credited feed's own title, or `None` when the node holds no
    /// feed for it.
    pub(crate) title: Option<String>,
    /// The different raw `rel` values the shared albums give this feed,
    /// sorted. Empty when no album states one.
    pub(crate) roles: Vec<String>,
    /// The number of shared confirmed albums.
    pub(crate) album_count: Option<i64>,
}

/// A page or album title, ready to view (ADR 0077 Accepted Refinements,
/// R3-10, R3-14).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TitleDisplay {
    /// The feed's own stated title.
    Stated(String),
    /// The feed's GUID. The feed states no title.
    Missing(String),
}

impl TitleDisplay {
    /// The label the page shows next to a missing title.
    pub(crate) fn missing_label() -> &'static str {
        label("item-feed-title-missing")
    }

    pub(crate) fn from_stated(title: Option<&str>, guid: &str) -> Self {
        match title.map(str::trim).filter(|title| !title.is_empty()) {
            Some(title) => Self::Stated(title.to_owned()),
            None => Self::Missing(guid.to_owned()),
        }
    }

    /// The title text, ready to view: the stated title, or the GUID when
    /// the feed states none.
    #[must_use]
    pub(crate) fn text(&self) -> &str {
        match self {
            Self::Stated(text) | Self::Missing(text) => text,
        }
    }
}

/// The artist of one album, from `remote_release_artist` (R3-14). `None`
/// when the entry states no artist. The view model invents no placeholder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AlbumArtistDisplay {
    pub(crate) name: String,
    pub(crate) source: Option<String>,
}

impl AlbumArtistDisplay {
    /// The artist name, with its stored owner as supporting text (ADR 0075
    /// Decision I, packet 004 R4-05). A missing source shows the name
    /// alone. The screen composes no text of its own.
    #[must_use]
    pub(crate) fn display_text(&self) -> String {
        self.source.as_deref().map_or_else(
            || self.name.clone(),
            |source| {
                message(
                    "item-feed-album-artist-source",
                    &[
                        ("name", self.name.as_str().into()),
                        ("source", source.into()),
                    ],
                )
            },
        )
    }
}

/// The open action of a release row (ADR 0085 Decision 7 design, Required
/// Change 7). The view model decides its availability: a row with no feed
/// GUID has no open action, so [`PublisherPageAlbumVm::open`] is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReleaseRowOpenAction {
    /// The release this action opens. The one release route then selects
    /// the Library source or the Index source (ADR 0084 Decision 4).
    pub(crate) key: ReleaseKey,
    /// The accessibility label, for example "Open the release Face Pale".
    pub(crate) a11y_label: String,
}

/// The open action of a playlist row of a feed page (musicindex ADR 0081
/// R-CURATOR-3). The row opens the public playlist page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistRowOpenAction {
    /// The GUID of the playlist feed.
    pub(crate) feed_guid: String,
    /// The accessibility label, for example "Open the playlist IAM".
    pub(crate) a11y_label: String,
}

/// One album row, ready to view (ADR 0085 Decision 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublisherPageAlbumVm {
    pub(crate) feed_guid: Option<String>,
    pub(crate) title: TitleDisplay,
    pub(crate) image_url: Option<String>,
    pub(crate) artist: Option<AlbumArtistDisplay>,
    /// R3-09: an owned album with `publisher_lists_music = false` or an
    /// unresolved link.
    pub(crate) not_listed: bool,
    pub(crate) in_library: bool,
    /// The download-state icon of this row (ADR 0101 Decision 6, amended
    /// 2026-10-22; ADR 0084 task 033), built from [`Self::in_library`].
    /// This page holds no per-track download count and no live queue
    /// fact for a release named by another feed, so the icon is always
    /// the binary [`ReleaseDownloadStateVm::in_library`] (Flag).
    pub(crate) download_state: ReleaseDownloadStateVm,
    /// A one-side or conflict row names each stated role and its feed (ADR 0126 Decision 11.3). A row of
    /// the section "Matched by name" tells that the relation is inferred
    /// from the name (ADR 0084 Decision 7). `None` in every other section:
    /// its heading already tells the relation.
    pub(crate) detail_line: Option<String>,
    /// The open action of this row. `None` when the row has no feed GUID.
    pub(crate) open: Option<ReleaseRowOpenAction>,
    /// The selection facts of this row (ADR 0084 Decision 10, packet
    /// 018). [`Self::album_vm`] gives [`RowSelectionVm::none`]. The app
    /// layer sets the facts of the detail selection before it renders.
    pub(crate) selection: RowSelectionVm,
    /// The kind of the release (ADR 0084 Decision 5), from its track
    /// count. The row menu of a Library release names the kind of the
    /// Library release.
    pub(crate) kind: ReleaseKind,
    /// The "⋯" menu and the right-click menu of the row (ADR 0084 task
    /// 031). The view model gives `None`. The app layer sets the menu of
    /// `release_row_menu` before it renders.
    pub(crate) menu: Option<ReleaseRowMenuVm>,
    /// The date that the order Newest uses, as a Unix time. `None` when the
    /// source gives no date. A section offers Newest only when each of its
    /// rows has one (musicindex ADR 0053 R-LIST-9 item 1).
    pub(crate) date: Option<i64>,
    /// The open action of a playlist row (musicindex ADR 0081
    /// R-CURATOR-3). A playlist row has no release open action, no
    /// selection, no menu and no download state, so `open` is `None`.
    pub(crate) playlist_open: Option<PlaylistRowOpenAction>,
}

impl PublisherPageAlbumVm {
    /// Uses the Releases state with current queue facts (ADR 0124 Decision 6).
    pub(crate) fn refresh_download_state(
        &mut self,
        lookup: &impl crate::view_models::search_results::SearchLibraryLookup,
    ) {
        if let Some(open) = &self.open {
            if let Some(state) = lookup.library_icon(
                &crate::view_models::detail_selection::DetailRowKey::Release(open.key.clone()),
            ) {
                self.download_state = state;
            }
        }
    }

    /// The Library icon keeps its target while a job runs (ADR 0124 Decision 6).
    pub(crate) fn library_icon_target(
        &self,
    ) -> Option<crate::view_models::release_row_actions::ReleaseRowTarget> {
        self.menu
            .as_ref()
            .map(|menu| menu.target.clone())
            .or_else(|| {
                self.open.as_ref().map(|open| {
                    crate::view_models::release_row_actions::ReleaseRowTarget {
                        key: open.key.clone(),
                        title: match &self.title {
                            TitleDisplay::Stated(text) | TitleDisplay::Missing(text) => {
                                text.clone()
                            }
                        },
                        feed_id: None,
                    }
                })
            })
    }

    /// The mark on an owned album that this feed does not list (ADR 0077
    /// Accepted Refinements R3-09, ADR 0085 Decision 3 V3 carry-over).
    pub(crate) fn not_listed_label() -> &'static str {
        label("item-feed-release-not-listed")
    }

    /// The element id of the row in the section with the heading
    /// `section_heading`. The id of its menu starts with it. A release can
    /// show in two sections of one page, so the id holds the section.
    /// Thus each row has its own menu state (ADR 0084 task 031, review
    /// correction F of 2026-10-21).
    #[must_use]
    pub(crate) fn element_id(&self, section_heading: &str) -> String {
        match &self.feed_guid {
            Some(feed_guid) => format!("publisher-album:{section_heading}:{feed_guid}"),
            None => format!(
                "publisher-album:{section_heading}:no-guid:{}",
                self.title.text()
            ),
        }
    }
}

/// The track count of a release row. A missing or negative count is 0.
fn album_track_count(album: &PublisherPageAlbumFact) -> usize {
    usize::try_from(album.track_count.unwrap_or(0)).unwrap_or(0)
}

/// One section of a feed page, ready to view (ADR 0085 Decision 3). A
/// release appears in exactly one section. An empty section is absent:
/// [`PublisherPageVm::sections`] never builds one with no row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublisherPageSectionVm {
    /// The fixed English key for section controls and element IDs.
    pub(crate) heading: String,
    pub(crate) rows: Vec<PublisherPageAlbumVm>,
    /// The optional note under the heading (ADR 0126 Decision 11.3).
    pub(crate) note: Option<&'static str>,
    /// The status of the `MusicIndex` part of the section. Only the
    /// section "Matched by name" has one.
    pub(crate) status: Option<ReleaseListStatus>,
    /// The control at the right end of the heading: the sort menu, the view
    /// icons (musicindex ADR 0053 R-LIST-9). `None`
    /// below `SECTION_CONTROL_MIN_ROWS` rows. [`PublisherPageVm::sections`]
    /// gives `None`, and `order_release_sections` sets it.
    pub(crate) controls: Option<ReleaseSectionControlsVm>,
    /// The view of the rows. The view model gives `Rows`, and
    /// `order_release_sections` sets the view of a section that has controls.
    pub(crate) view: ListView,
}

impl PublisherPageSectionVm {
    /// The heading shown above the rows.
    pub(crate) fn display_heading(&self) -> String {
        let text = match self.heading.as_str() {
            PublisherPageVm::ALBUMS_AND_EPS_HEADING => label("item-feed-albums-and-eps-heading"),
            PublisherPageVm::SINGLES_HEADING => label("library-row-kind-singles"),
            PublisherPageVm::MATCHED_BY_NAME_HEADING => PublisherPageVm::matched_by_name_label(),
            PublisherPageVm::PLAYLISTS_HEADING => label("library-playlists-heading"),
            PublisherPageVm::ROLE_FROM_RELEASE_HEADING => {
                label("item-named-feed-role-from-release")
            }
            PublisherPageVm::CONFLICT_HEADING => label("item-feed-role-conflict-heading"),
            PublisherPageVm::CLAIMS_HEADING => label("item-feed-claims-heading"),
            heading => {
                return heading
                    .strip_prefix(PublisherPageVm::AS_ROLES_PREFIX)
                    .map_or_else(
                        || heading.to_owned(),
                        |roles| message("item-feed-as-roles-heading", &[("roles", roles.into())]),
                    );
            }
        };
        text.to_owned()
    }
}

/// One shared releases entry, ready to view (ADR 0082 Decision 5).
/// `PublisherPageVm::shares_albums_with` builds one of these from each
/// `co_credited_feeds` item that carries a feed GUID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CoCreditedFeedVm {
    pub(crate) title: TitleDisplay,
    pub(crate) roles: Vec<String>,
    /// The number of shared confirmed albums. `None` when the response
    /// states no count: the view model invents no value for it.
    pub(crate) album_count: Option<i64>,
    /// The GUID of the feed page this entry opens. The screen builds no
    /// action target of its own.
    pub(crate) publisher_feed_guid: String,
    /// The accessibility label of the open-feed action.
    pub(crate) a11y_label: String,
}

impl CoCreditedFeedVm {
    /// The count and the roles of the shared releases (musicindex ADR 0085 R-WORD-10).
    #[must_use]
    pub(crate) fn count_and_roles_text(&self) -> String {
        let count = self.album_count.map(display_count);
        match (count, self.roles.is_empty()) {
            (Some(count), true) => message("item-feed-shared-release-count", &[("count", count)]),
            (Some(count), false) => message(
                "item-feed-shared-release-count-roles",
                &[("count", count), ("roles", self.roles.join(" ").into())],
            ),
            (None, false) => message(
                "item-feed-shared-release-roles",
                &[("roles", self.roles.join(" ").into())],
            ),
            (None, true) => label("item-feed-shared-release-no-roles").to_owned(),
        }
    }
}

/// The state of the albums that are not in the Library (R3-02a).
///
/// The view model gives a display state, never a transport error. The
/// report comes first, and the technical detail follows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OtherAlbumsStatus {
    /// The request for these albums succeeded, or the page needs none.
    Loaded,
    /// The request failed. The Library albums stay on the page.
    Unavailable {
        report: &'static str,
        detail: String,
    },
}

impl OtherAlbumsStatus {
    /// The report for a failed request for the other releases of a feed.
    pub(crate) fn unavailable_report() -> &'static str {
        label("item-feed-other-releases-failed")
    }
}

/// Display state of the mounted feed page while it loads, when its fetch
/// fails, or when none is open (ADR 0077 packet 004). The app layer only
/// selects which state applies; this module decides its text, the same as
/// `OtherAlbumsStatus`. A `Failed` state gives a report first, and its
/// technical detail after it, apart from the report (R3-02a). This type
/// carries no transport error: the app layer turns one into text before it
/// reaches here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PublisherPageLoadDisplay {
    Loading {
        message: String,
    },
    Failed {
        report: &'static str,
        detail: String,
    },
    Empty {
        message: String,
    },
}

impl PublisherPageLoadDisplay {
    /// The report for a feed page that failed to load.
    pub(crate) fn failed_report() -> &'static str {
        label("item-feed-page-failed")
    }

    /// The message shown when no feed page is open.
    pub(crate) fn empty_message() -> &'static str {
        label("item-feed-page-empty")
    }

    /// The display for a feed page in flight (packet 004).
    #[must_use]
    pub(crate) fn loading(context: PublisherPageContext, publisher_feed_guid: &str) -> Self {
        Self::Loading {
            message: {
                let args = [("guid", publisher_feed_guid.into())];
                match context {
                    PublisherPageContext::Library => {
                        message("item-feed-page-loading-library", &args)
                    }
                    PublisherPageContext::Index => message("item-feed-page-loading-index", &args),
                }
            },
        }
    }

    /// The display for a feed page whose fetch failed. `detail` is the
    /// transport error, already turned into text by the app layer.
    #[must_use]
    pub(crate) fn failed(detail: impl Into<String>) -> Self {
        Self::Failed {
            report: Self::failed_report(),
            detail: detail.into(),
        }
    }

    /// The display for a frame with no mounted feed page.
    #[must_use]
    pub(crate) fn empty() -> Self {
        Self::Empty {
            message: Self::empty_message().to_owned(),
        }
    }
}

/// The role of a feed page header dot (musicindex ADR 0102 R-WORD-3 item 2).
/// The screen maps each role to its entity color (ADR 0012 item 5).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeaderRole {
    Artist,
    Label,
    Host,
    Author,
    Curator,
    Producer,
    Network,
    Hosting,
    Sponsor,
    /// The publisher color: a feed with no known role that is definitely not
    /// an artist.
    Publisher,
    /// The feed color, for a publisher feed with no role (R-WORD-3 item 5).
    Feed,
}

/// The type label of a feed page (musicindex ADR 0102 R-WORD-3). `word` is
/// the word of the page title and of the header badge (item 6). `role` gives
/// the dot color. `confirmed` is true when both sides give the role, and false
/// when the role is inferred or one side gives it (item 3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeaderBadge {
    pub(crate) role: HeaderRole,
    pub(crate) word: String,
    pub(crate) confirmed: bool,
}

/// The entity color of one known role (ADR 0012 item 5).
pub(crate) const fn header_role_for(role: KnownRole) -> HeaderRole {
    match role {
        KnownRole::Artist => HeaderRole::Artist,
        KnownRole::Label => HeaderRole::Label,
        KnownRole::Hosting => HeaderRole::Hosting,
        KnownRole::Curator => HeaderRole::Curator,
        KnownRole::Producer => HeaderRole::Producer,
        KnownRole::Host => HeaderRole::Host,
        KnownRole::Author => HeaderRole::Author,
        KnownRole::Network => HeaderRole::Network,
        KnownRole::Sponsor => HeaderRole::Sponsor,
    }
}

/// The confirmation level of a feed (ADR 0085 Decision 2). The Artists list
/// shows no level word; only the feed page header shows it (Decision 3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FeedLevel {
    /// One row has `album_names_as` `publisher`, `role_agreement` `both`,
    /// and a role set that contains `artist`.
    Artist,
    /// No row has `role_agreement` `both`. A row with `two_way_validated`
    /// true has `album_names_as` `publisher` and `named_rank` 1.
    UnverifiedArtist,
    /// Each other page.
    None,
}

impl FeedLevel {
    /// The header text of the `Artist` level, and the frame title of the
    /// `Artist` and `UnverifiedArtist` levels (ADR 0085 Decision 7).
    pub(crate) fn artist_label() -> &'static str {
        label("library-row-kind-artist")
    }
    /// The header text of the `UnverifiedArtist` level.
    pub(crate) fn role_from_release_label() -> &'static str {
        label("library-artist-row-inferred")
    }

    /// The header fact value of this level. `None` adds no header fact.
    #[must_use]
    pub(crate) fn header_text(self) -> Option<&'static str> {
        match self {
            Self::Artist => Some(Self::artist_label()),
            Self::UnverifiedArtist => Some(Self::role_from_release_label()),
            Self::None => None,
        }
    }
}

/// The derived artist count of a feed (ADR 0077 Task 007). `MusicIndex`
/// derives it from album credits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DerivedArtistCount {
    pub(crate) count: i64,
    pub(crate) names: Vec<String>,
}

impl DerivedArtistCount {
    /// The derived count and the artist names (ADR 0075 Decision I).
    #[must_use]
    pub(crate) fn display_text(&self) -> String {
        let count = display_count(self.count);
        if self.names.is_empty() {
            message("item-feed-derived-artist-count", &[("count", count)])
        } else {
            message(
                "item-feed-derived-artist-count-names",
                &[("count", count), ("names", self.names.join(", ").into())],
            )
        }
    }
}

fn display_count(count: i64) -> Value<'static> {
    usize::try_from(count).map_or_else(|_| count.to_string().into(), Value::Count)
}

/// One header fact of a feed page, ready to view (packet 004). The screen
/// shows each fact as a label/value pair. It decides no label and composes
/// no text of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublisherPageHeaderFact {
    pub(crate) label: &'static str,
    pub(crate) value: String,
}

/// The feed page view model (ADR 0077 Task 003). The type keeps its name:
/// ADR 0085 Decision 1 bars the word from interface text, not from a code
/// identifier.
pub(crate) struct PublisherPageVm {
    facts: PublisherPageFacts,
    matched_by_name: Option<MatchedByNameFacts>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PublisherPageHeaderAction {
    Funding {
        url: String,
        label: String,
        tooltip: String,
        a11y_label: String,
    },
    /// The musicindex.org link. `None` shows the text for a feed that is
    /// not in the Index.
    MusicIndex(Option<String>),
}

/// The facts of the feed page section "Matched by name" (ADR 0084 Decision
/// 7, amendment of 2026-10-20). Only a feed page in the Library context
/// has them (packet 017 decision D14).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct MatchedByNameFacts {
    /// Each name key that matches exactly this feed, in key order.
    pub(crate) keys: Vec<ArtistNameKey>,
    /// The Library releases of each key.
    pub(crate) library: Vec<NameLevelLibraryRelease>,
    /// The `MusicIndex` part of each key, as one state.
    pub(crate) index: NameLevelIndexState,
    /// Each feed GUID of a Library release whose identity is not one of
    /// the keys.
    pub(crate) other_identity_feed_guids: BTreeSet<String>,
}

impl PublisherPageVm {
    /// The musicindex.org address of this feed page.
    #[must_use]
    pub(crate) fn musicindex_url(&self) -> Option<String> {
        let guid = self.facts.publisher_feed_guid.as_str();
        (!guid.is_empty()).then(|| {
            crate::view_models::musicindex_link::page_url(
                crate::view_models::musicindex_link::MusicIndexTarget::Feed(guid),
            )
        })
    }

    /// The funding links precede the musicindex.org link in the header.
    #[must_use]
    pub(crate) fn header_actions(&self) -> Vec<PublisherPageHeaderAction> {
        let mut actions = self
            .facts
            .funding_links
            .iter()
            .map(|link| {
                let display = crate::view_models::entity_detail::funding_link_display(link);
                PublisherPageHeaderAction::Funding {
                    url: link.url.clone(),
                    label: display.label,
                    tooltip: display.tooltip,
                    a11y_label: display.a11y_label,
                }
            })
            .collect::<Vec<_>>();
        actions.push(PublisherPageHeaderAction::MusicIndex(self.musicindex_url()));
        actions
    }

    /// The podroll section, when the API gives at least one display row.
    #[must_use]
    pub(crate) fn podroll(&self) -> Option<PodrollSectionVm> {
        (!self.facts.podroll_rows.is_empty()).then(|| PodrollSectionVm {
            heading: podroll_heading(),
            rows: self.facts.podroll_rows.clone(),
        })
    }

    /// Row label for the "No title" fact, shown only when the feed states
    /// no title.
    pub(crate) fn title_label() -> &'static str {
        label("item-feed-title-fact")
    }
    /// Row label for the confirmation level fact (ADR 0085 Decision 2).
    pub(crate) fn level_label() -> &'static str {
        label("item-feed-confirmation")
    }
    /// Row label for the agreed roles fact (ADR 0082 Decision 4).
    pub(crate) fn roles_label() -> &'static str {
        label("item-feed-roles")
    }
    /// Row label for the confirmed artist count fact (ADR 0077 Task 007):
    /// the artists of the albums that name this feed.
    pub(crate) fn confirmed_artists_label() -> &'static str {
        label("item-feed-confirmed-artist-count")
    }
    /// Row label for the unconfirmed artist count fact (ADR 0077 Task 007):
    /// the artists of the albums that this feed lists without a link back.
    pub(crate) fn unconfirmed_artists_label() -> &'static str {
        label("item-feed-unconfirmed-artist-count")
    }
    /// Heading of the shared releases section on a label page (musicindex
    /// ADR 0085 R-WORD-10 item 1).
    pub(crate) fn shared_releases_heading_label() -> &'static str {
        label("item-feed-shared-releases-label-heading")
    }
    /// Heading of the shared releases section on an artist page (musicindex
    /// ADR 0085 R-WORD-10 item 1).
    pub(crate) fn shared_releases_heading_artist() -> &'static str {
        label("item-feed-shared-releases-artist-heading")
    }
    /// Heading of the shared releases section on a page of each other kind
    /// (musicindex ADR 0085 R-WORD-10 item 1).
    pub(crate) fn shared_releases_heading_other() -> &'static str {
        label("item-feed-shared-releases-heading")
    }
    /// The note below the shared releases heading (musicindex ADR 0085
    /// R-WORD-10 item 2).
    pub(crate) fn shared_releases_note() -> &'static str {
        label("item-feed-shared-releases-note")
    }

    /// The heading of the shared releases section. It follows the kind of
    /// the page, which the header badge gives (musicindex ADR 0085
    /// R-WORD-10 item 1).
    #[must_use]
    pub(crate) fn shared_releases_heading(&self) -> &'static str {
        match self.header_badge().role {
            HeaderRole::Label => Self::shared_releases_heading_label(),
            HeaderRole::Artist => Self::shared_releases_heading_artist(),
            _ => Self::shared_releases_heading_other(),
        }
    }

    /// Heading of the discography section for an Album or an EP (ADR 0085
    /// Decision 3, ADR 0084 Decision 6).
    pub(crate) const ALBUMS_AND_EPS_HEADING: &'static str = "Albums and EPs";
    /// Heading of the discography section for a Single.
    pub(crate) const SINGLES_HEADING: &'static str = "Singles";
    /// Section key of the releases of a matched name (ADR 0084
    /// Decision 7, amendment of 2026-10-20).
    pub(crate) const MATCHED_BY_NAME_HEADING: &'static str = "Matched by name";
    /// The shown heading of the section "Matched by name".
    pub(crate) fn matched_by_name_label() -> &'static str {
        label("item-feed-matched-by-name-heading")
    }
    /// The note of the section "Matched by name".
    pub(crate) fn matched_by_name_note() -> &'static str {
        label("item-feed-matched-by-name-note")
    }
    /// Heading of the section of the confirmed playlists (musicindex ADR
    /// 0081 R-CURATOR-3).
    pub(crate) const PLAYLISTS_HEADING: &'static str = "Playlists";
    /// Section key for a stated role that has no confirmation.
    pub(crate) const ROLE_FROM_RELEASE_HEADING: &'static str = "Role from the release";
    pub(crate) fn conflict_note() -> &'static str {
        label("item-feed-role-conflict-note")
    }
    pub(crate) const CONFLICT_HEADING: &'static str = "Links that disagree on the role";
    /// Heading of the section for one-way links.
    pub(crate) const CLAIMS_HEADING: &'static str = "Claims";
    const AS_ROLES_PREFIX: &'static str = "As ";

    /// The frame title of a feed that is never the first named feed of an
    /// album, with no agreed role and no side that states `artist` (ADR
    /// 0085 Decision 7). This is the one place that names a feed
    /// "publisher" (ADR 0085 Decision 1).
    pub(crate) fn frame_title_publisher() -> &'static str {
        label("item-feed-page-publisher")
    }
    /// The frame title of each other page, including one that has not
    /// loaded (ADR 0085 Decision 7).
    pub(crate) fn frame_title_feed() -> &'static str {
        label("shell-page-feed")
    }

    #[must_use]
    pub(crate) const fn new(facts: PublisherPageFacts) -> Self {
        Self {
            facts,
            matched_by_name: None,
        }
    }

    /// R3-10: the feed's own title, or its GUID with the "No title" label.
    #[must_use]
    pub(crate) fn title(&self) -> TitleDisplay {
        TitleDisplay::from_stated(
            self.facts.feed_title.as_deref(),
            &self.facts.publisher_feed_guid,
        )
    }

    /// The page title text, ready to view (R4-04). `Missing` gives the
    /// feed's own GUID: the same fallback `title` gives for the page.
    #[must_use]
    pub(crate) fn title_text(&self) -> String {
        self.title().text().to_owned()
    }

    /// The feed's own channel image URL, ready for the app layer to
    /// resolve through the shared thumbnail path (ADR 0085 Decision 7
    /// design, Required Change 7). `None` when neither side states one.
    #[must_use]
    pub(crate) fn header_image_url(&self) -> Option<String> {
        self.facts.feed_image_url.clone()
    }

    /// The header art of the page (ADR 0084 Decision 12). The channel
    /// image of the feed shows as a square. With no channel image, or when
    /// it does not load, the first four images of
    /// [`Self::album_image_urls`] show in the logo frame.
    #[must_use]
    pub(crate) fn collection_art(&self) -> CollectionArtVm {
        CollectionArtVm::resolve(
            self.header_image_url().as_deref(),
            self.album_image_urls(),
            CollectionKind::Artist,
        )
    }

    /// The glow behind the header (ADR 0101 Decision 4, musicindex ADR 0021
    /// R-ART-5). The channel image of the feed is the one candidate. With no
    /// channel image, or when it does not read, the candidates are the first
    /// eight album images in the sequence of `album_image_urls`, which is
    /// the sequence of the mosaic. A feed with the role label has the label
    /// color. Each other feed has the artist color. The albums arrive while
    /// the page loads, so the glow has the scope of the feed, and the page
    /// keeps its last glow while a new one prepares.
    #[must_use]
    pub(crate) fn header_glow(&self) -> HeaderGlowVm {
        let entity = match self.header_badge().role {
            HeaderRole::Label => GlowEntity::Label,
            _ => GlowEntity::Artist,
        };
        HeaderGlowVm::resolve(
            entity,
            self.facts.feed_image_url.as_deref(),
            self.album_image_urls(),
        )
        .with_scope(format!("feed:{}", self.facts.publisher_feed_guid))
    }

    /// The confirmation level of this feed (ADR 0085 Decision 2). It reads
    /// only `album_names_as`, `role_agreement`, `role`, `two_way_validated`
    /// and `named_rank`.
    #[must_use]
    pub(crate) fn level(&self) -> FeedLevel {
        let artist_confirmed = self.facts.albums.iter().any(|album| {
            album.album_names_as == Some(AlbumNamesAs::Publisher)
                && album.role_agreement == Some(RoleAgreement::Both)
                && known_roles(album.role.as_deref()).contains(&KnownRole::Artist)
        });
        if artist_confirmed {
            return FeedLevel::Artist;
        }
        let any_agreed_role = self
            .facts
            .albums
            .iter()
            .any(|album| album.role_agreement == Some(RoleAgreement::Both));
        if any_agreed_role {
            return FeedLevel::None;
        }
        let unverified = self.facts.albums.iter().any(|album| {
            album.two_way_validated == Some(true)
                && album.album_names_as == Some(AlbumNamesAs::Publisher)
                && album.named_rank == Some(1)
        });
        if unverified {
            FeedLevel::UnverifiedArtist
        } else {
            FeedLevel::None
        }
    }

    /// The frame title of this feed page (ADR 0085 Decision 7). It is the word
    /// of the type label, so the title and the header badge agree (musicindex
    /// ADR 0102 R-WORD-3 item 6).
    #[must_use]
    pub(crate) fn frame_title(&self) -> String {
        self.header_badge().word
    }

    /// The type label of this feed page (ADR 0085 Decision 7, musicindex ADR
    /// 0037 R-WORD-7). The page title and the header badge both read this
    /// function. The word lists each known role in the sequence of ADR 0097
    /// R-ROLE-1. The dot has the color and the fill of the first role.
    #[must_use]
    pub(crate) fn header_badge(&self) -> HeaderBadge {
        let agreed = self.agreed_known_roles();
        let level = self.level();
        let mut roles = agreed.clone();
        // One side can give a role (musicindex ADR 0102 R-WORD-3 item 3).
        for album in &self.facts.albums {
            roles.extend(rel_known_roles(album.publisher_rel.as_deref()));
            roles.extend(rel_known_roles(album.music_rel.as_deref()));
        }
        // The level Artist or role from the release gives "Artist" when no side
        // states it (ADR 0085 Decision 7).
        if level != FeedLevel::None {
            roles.push(KnownRole::Artist);
        }
        roles.sort();
        roles.dedup();
        let Some(&first) = roles.first() else {
            // No side gives a known role, so the dot is hollow (musicindex
            // ADR 0097 R-ROLE-4).
            return if self.is_definitely_not_artist() {
                HeaderBadge {
                    role: HeaderRole::Publisher,
                    word: Self::frame_title_publisher().to_owned(),
                    confirmed: false,
                }
            } else {
                HeaderBadge {
                    role: HeaderRole::Feed,
                    word: Self::frame_title_feed().to_owned(),
                    confirmed: false,
                }
            };
        };
        // The dot is filled when the two sides give the first role
        // (musicindex ADR 0097 R-WORD-8). The level Artist gives "Artist".
        let confirmed =
            agreed.contains(&first) || (first == KnownRole::Artist && level == FeedLevel::Artist);
        HeaderBadge {
            role: header_role_for(first),
            word: type_label(&roles),
            confirmed,
        }
    }

    /// The ADR 0085 Decision 7 test for "definitely not an artist": no side
    /// states `artist`, and each named row has a known rank that is not 1.
    fn is_definitely_not_artist(&self) -> bool {
        let any_side_states_artist = self.facts.albums.iter().any(|album| {
            rel_known_roles(album.publisher_rel.as_deref()).contains(&KnownRole::Artist)
                || rel_known_roles(album.music_rel.as_deref()).contains(&KnownRole::Artist)
        });
        let named_rows: Vec<&PublisherPageAlbumFact> = self
            .facts
            .albums
            .iter()
            .filter(|album| album.album_names_as == Some(AlbumNamesAs::Publisher))
            .collect();
        let each_named_rank_known_and_not_one = !named_rows.is_empty()
            && named_rows
                .iter()
                .all(|album| matches!(album.named_rank, Some(rank) if rank != 1));
        !any_side_states_artist && each_named_rank_known_and_not_one
    }

    /// The header facts of this page, ready to view (ADR 0085 Decision 2,
    /// ADR 0082 Decision 4). The screen shows each fact as a label/value
    /// pair; it decides no label and composes no text.
    #[must_use]
    pub(crate) fn header_facts(&self) -> Vec<PublisherPageHeaderFact> {
        let mut facts = Vec::new();
        if let Some(level_text) = self.level().header_text() {
            facts.push(PublisherPageHeaderFact {
                label: Self::level_label(),
                value: level_text.to_owned(),
            });
        }
        // The fact lists only the known roles, in the R-ROLE-1 sequence. It
        // does not show when no known role stays (musicindex ADR 0097
        // R-ROLE-6 items 1, 2, 4 and 5).
        let agreed_roles = self.agreed_known_roles();
        if !agreed_roles.is_empty() {
            facts.push(PublisherPageHeaderFact {
                label: Self::roles_label(),
                value: agreed_roles
                    .iter()
                    .map(|role| role.screen_word(localization::language()))
                    .collect::<Vec<_>>()
                    .join(", "),
            });
        }
        if matches!(self.title(), TitleDisplay::Missing(_)) {
            facts.push(PublisherPageHeaderFact {
                label: Self::title_label(),
                value: TitleDisplay::missing_label().to_owned(),
            });
        }
        if let Some(count) = self.confirmed_artist_count() {
            facts.push(PublisherPageHeaderFact {
                label: Self::confirmed_artists_label(),
                value: count.display_text(),
            });
        }
        if let Some(count) = self.unconfirmed_artist_count() {
            facts.push(PublisherPageHeaderFact {
                label: Self::unconfirmed_artists_label(),
                value: count.display_text(),
            });
        }
        facts
    }

    /// The known roles of the agreed rows, in the R-ROLE-1 sequence (ADR
    /// 0082 Decision 4, musicindex ADR 0097 R-ROLE-6). An agreed "label,
    /// producer" row gives both roles. An unknown word gives no role. Empty
    /// when the page has no agreed row with a known role.
    fn agreed_known_roles(&self) -> Vec<KnownRole> {
        // A confirmed playlist link that agrees on a role also gives that
        // role (musicindex ADR 0081 R-CURATOR-3 items 2 and 5).
        let combined = self
            .facts
            .albums
            .iter()
            .chain(
                self.facts
                    .playlists
                    .iter()
                    .filter(|playlist| playlist.two_way_validated == Some(true)),
            )
            .filter(|album| album.role_agreement == Some(RoleAgreement::Both))
            .filter_map(|album| album.role.as_deref())
            .collect::<Vec<_>>()
            .join(",");
        known_roles(Some(&combined))
    }

    /// The sections of this feed page, in the sequence of ADR 0085
    /// Decision 3. A section with no row is absent. Each release appears
    /// one time. The Library context and the Index context give the same
    /// sections for the same facts (ADR 0084 Decision 4): the owning query
    /// already joins the Library rows and the other rows into one list
    /// before this method runs.
    #[must_use]
    pub(crate) fn sections(&self) -> Vec<PublisherPageSectionVm> {
        let mut albums_and_eps = Vec::new();
        let mut singles = Vec::new();
        let mut as_roles: BTreeMap<String, Vec<PublisherPageAlbumVm>> = BTreeMap::new();
        let mut conflicts = Vec::new();
        let mut one_side = Vec::new();
        let mut listed_only = Vec::new();
        let mut playlists = Vec::new();
        let feed_title_text = self.title_text();

        for album in &self.facts.albums {
            match Self::section_bucket(album) {
                SectionBucket::Discography => {
                    let vm = Self::album_vm(album, None);
                    if vm.kind.is_single() {
                        singles.push(vm);
                    } else {
                        albums_and_eps.push(vm);
                    }
                }
                SectionBucket::AsRoles => {
                    // Only the known roles, in the R-ROLE-1 sequence, with
                    // the "and" join (musicindex ADR 0097 R-ROLE-6).
                    let words: Vec<String> = known_roles(album.role.as_deref())
                        .into_iter()
                        .map(|role| role.screen_word(localization::language()).to_lowercase())
                        .collect();
                    let heading = format!("{}{}", Self::AS_ROLES_PREFIX, role_list_text(&words));
                    as_roles
                        .entry(heading)
                        .or_default()
                        .push(Self::album_vm(album, None));
                }
                bucket @ (SectionBucket::OneSide | SectionBucket::Conflict) => {
                    let role_line = stated_sides_text(
                        &feed_title_text,
                        album.publisher_rel.as_deref(),
                        album.music_rel.as_deref(),
                    );
                    let rows = if bucket == SectionBucket::OneSide {
                        &mut one_side
                    } else {
                        &mut conflicts
                    };
                    rows.push(Self::album_vm(album, Some(role_line)));
                }
                SectionBucket::ListedOnly => {
                    listed_only.push(Self::album_vm(album, None));
                }
            }
        }
        // ADR 0126 Decision 11.3: conflicts share one section across release kinds.
        // One-side playlists stay in "Playlists" (musicindex ADR 0081 R-CURATOR-3).
        for playlist in &self.facts.playlists {
            match Self::playlist_bucket(playlist) {
                PlaylistBucket::Confirmed => playlists.push(Self::playlist_vm(playlist, None)),
                PlaylistBucket::Conflict => {
                    let role_line = stated_sides_text(
                        &feed_title_text,
                        playlist.publisher_rel.as_deref(),
                        playlist.music_rel.as_deref(),
                    );
                    conflicts.push(Self::playlist_vm(playlist, Some(role_line)));
                }
                PlaylistBucket::ListedOnly => listed_only.push(Self::playlist_vm(playlist, None)),
            }
        }

        let mut sections: Vec<PublisherPageSectionVm> = [
            (Self::ALBUMS_AND_EPS_HEADING.to_owned(), albums_and_eps),
            (Self::SINGLES_HEADING.to_owned(), singles),
        ]
        .into_iter()
        .chain(as_roles)
        // The release sections come first (R-CURATOR-3 item 4).
        .chain([
            (Self::PLAYLISTS_HEADING.to_owned(), playlists),
            (Self::ROLE_FROM_RELEASE_HEADING.to_owned(), one_side),
            (Self::CONFLICT_HEADING.to_owned(), conflicts),
            (Self::CLAIMS_HEADING.to_owned(), listed_only),
        ])
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(heading, rows)| PublisherPageSectionVm {
            note: (heading == Self::CONFLICT_HEADING).then_some(Self::conflict_note()),
            heading,
            rows,
            status: None,
            controls: None,
            view: ListView::Rows,
        })
        .collect();
        if let Some(section) = self.matched_by_name_section(&sections) {
            sections.push(section);
        }
        sections
    }

    /// The section "Matched by name" (ADR 0084 Decision 7, amendment of
    /// 2026-10-20), after each other section. It lists the releases of
    /// each name that matches exactly this feed, newest first, with no
    /// split by kind. A row whose feed GUID is in another section is
    /// absent, so each release shows one time. The section shows when it
    /// has a row, or while its `MusicIndex` part loads or after it fails.
    fn matched_by_name_section(
        &self,
        other_sections: &[PublisherPageSectionVm],
    ) -> Option<PublisherPageSectionVm> {
        let facts = self.matched_by_name.as_ref()?;
        if facts.keys.is_empty() {
            return None;
        }
        let shown: BTreeSet<&str> = other_sections
            .iter()
            .flat_map(|section| section.rows.iter())
            .filter_map(|row| row.feed_guid.as_deref())
            .collect();
        let rows: Vec<PublisherPageAlbumVm> = name_level_rows(
            &facts.library,
            &facts.index,
            &facts.other_identity_feed_guids,
            true,
        )
        .into_iter()
        .map(|row| row.row)
        .filter(|row| {
            row.feed_guid
                .as_deref()
                .is_none_or(|guid| !shown.contains(guid))
        })
        .collect();
        let status = facts.index.status();
        let index_in_progress = matches!(
            facts.index,
            NameLevelIndexState::Loading | NameLevelIndexState::Failed { .. }
        );
        (!rows.is_empty() || index_in_progress).then(|| PublisherPageSectionVm {
            heading: Self::MATCHED_BY_NAME_HEADING.to_owned(),
            rows,
            note: Some(Self::matched_by_name_note()),
            status,
            controls: None,
            view: ListView::Rows,
        })
    }

    /// Returns this page with the facts of the section "Matched by name"
    /// (ADR 0084 Decision 7). The app layer builds the facts at each
    /// render, so a download or a removal changes the section in place.
    #[must_use]
    pub(crate) fn with_matched_by_name(mut self, facts: MatchedByNameFacts) -> Self {
        self.matched_by_name = Some(facts);
        self
    }

    /// The section of a playlist row (Stophammer ADR 0102 §2). A link is
    /// confirmed when the two feeds name each other and the roles do not
    /// conflict. `one_side` and no role count as confirmed.
    fn playlist_bucket(playlist: &PublisherPageAlbumFact) -> PlaylistBucket {
        if playlist.two_way_validated != Some(true) {
            return PlaylistBucket::ListedOnly;
        }
        if playlist.role_agreement == Some(RoleAgreement::Conflict) {
            PlaylistBucket::Conflict
        } else {
            PlaylistBucket::Confirmed
        }
    }

    /// The section a row belongs to (ADR 0085 Decision 3).
    fn section_bucket(album: &PublisherPageAlbumFact) -> SectionBucket {
        if album.album_names_as != Some(AlbumNamesAs::Publisher) {
            return SectionBucket::ListedOnly;
        }
        match &album.role_agreement {
            None => SectionBucket::Discography,
            Some(RoleAgreement::Both) => {
                // An agreed set with no known role has no role (musicindex
                // ADR 0097 R-ROLE-4), so it is a release with no stated role.
                let roles = known_roles(album.role.as_deref());
                if roles.is_empty() || roles.contains(&KnownRole::Artist) {
                    SectionBucket::Discography
                } else {
                    SectionBucket::AsRoles
                }
            }
            Some(RoleAgreement::OneSide) => SectionBucket::OneSide,
            Some(RoleAgreement::Conflict | RoleAgreement::Unknown(_)) => SectionBucket::Conflict,
        }
    }

    fn album_vm(album: &PublisherPageAlbumFact, role_line: Option<String>) -> PublisherPageAlbumVm {
        let guid = album.feed_guid.clone().unwrap_or_default();
        let title = TitleDisplay::from_stated(album.title.as_deref(), &guid);
        let artist = album.artist.clone().map(|name| AlbumArtistDisplay {
            name,
            source: album.artist_source.clone(),
        });
        let not_listed = album.music_names_publisher == Some(true)
            && (album.publisher_lists_music == Some(false)
                || matches!(
                    album.publisher_link_resolution,
                    Some(PublisherLinkResolution::Unresolved)
                ));
        let open = album
            .feed_guid
            .clone()
            .map(|feed_guid| ReleaseRowOpenAction {
                key: ReleaseKey::from_index_feed_guid(feed_guid),
                a11y_label: message(
                    "item-feed-open-release-accessible",
                    &[("title", title.text().into())],
                ),
            });
        PublisherPageAlbumVm {
            feed_guid: album.feed_guid.clone(),
            title,
            image_url: album.image_url.clone(),
            artist,
            not_listed,
            in_library: album.in_library,
            download_state: ReleaseDownloadStateVm::in_library(album.in_library),
            detail_line: role_line,
            open,
            selection: RowSelectionVm::none(),
            kind: ReleaseKind::resolve(None, album_track_count(album)),
            menu: None,
            date: album.newest_date,
            playlist_open: None,
        }
    }

    /// The row of one playlist (musicindex ADR 0081 R-CURATOR-3). It opens
    /// the public playlist page, not a release page.
    fn playlist_vm(
        playlist: &PublisherPageAlbumFact,
        role_line: Option<String>,
    ) -> PublisherPageAlbumVm {
        let mut vm = Self::album_vm(playlist, role_line);
        vm.open = None;
        vm.artist = None;
        vm.not_listed = false;
        vm.in_library = false;
        vm.playlist_open = playlist
            .feed_guid
            .clone()
            .filter(|guid| !guid.trim().is_empty())
            .map(|feed_guid| PlaylistRowOpenAction {
                a11y_label: message(
                    "item-feed-open-playlist-accessible",
                    &[("title", vm.title.text().into())],
                ),
                feed_guid,
            });
        vm
    }

    /// R3-11, R7-05 (ADR 0077 Task 007): the confirmed artist count.
    /// `None` when the response gives no confirmed count.
    #[must_use]
    pub(crate) fn confirmed_artist_count(&self) -> Option<DerivedArtistCount> {
        self.facts
            .confirmed_release_artist_count
            .map(|count| DerivedArtistCount {
                count,
                names: self.facts.confirmed_release_artists.clone(),
            })
    }

    /// R7-05 (ADR 0077 Task 007): the unconfirmed artist count. `None`
    /// when the response gives no unconfirmed count.
    #[must_use]
    pub(crate) fn unconfirmed_artist_count(&self) -> Option<DerivedArtistCount> {
        self.facts
            .unconfirmed_release_artist_count
            .map(|count| DerivedArtistCount {
                count,
                names: self.facts.unconfirmed_release_artists.clone(),
            })
    }

    /// R3-02a: the state of the albums that are not in the Library.
    #[must_use]
    pub(crate) fn other_albums_status(&self) -> OtherAlbumsStatus {
        match &self.facts.other_albums_failure {
            None => OtherAlbumsStatus::Loaded,
            Some(detail) => OtherAlbumsStatus::Unavailable {
                report: OtherAlbumsStatus::unavailable_report(),
                detail: detail.clone(),
            },
        }
    }

    /// Every distinct album artwork URL on this page, in every section
    /// (ADR 0077 packet 004, orchestrator fix 5). The app layer resolves
    /// each one through the shared thumbnail path, and passes the resolved
    /// map to the screen. The screen fetches no image of its own.
    #[must_use]
    pub(crate) fn album_image_urls(&self) -> Vec<String> {
        let mut urls: Vec<String> = self
            .facts
            .albums
            .iter()
            .filter_map(|album| album.image_url.clone())
            .collect();
        urls.sort_unstable();
        urls.dedup();
        urls
    }

    /// The shared releases section (ADR 0082 Decision 5): one entry for each
    /// `co_credited_feeds` item, with its title, its roles, its album
    /// count, and the GUID of the feed page it opens. An entry with no
    /// feed GUID has no page to open, so this drops it.
    #[must_use]
    pub(crate) fn shares_albums_with(&self) -> Vec<CoCreditedFeedVm> {
        self.facts
            .co_credited_feeds
            .iter()
            .filter_map(Self::co_credited_feed_vm)
            .collect()
    }

    fn co_credited_feed_vm(entry: &CoCreditedFeedFact) -> Option<CoCreditedFeedVm> {
        let guid = entry.feed_guid.clone()?;
        let title = TitleDisplay::from_stated(entry.title.as_deref(), &guid);
        let title_text = title.text().to_owned();
        Some(CoCreditedFeedVm {
            title,
            roles: entry.roles.clone(),
            album_count: entry.album_count,
            publisher_feed_guid: guid,
            a11y_label: message(
                "item-feed-open-accessible",
                &[("title", title_text.as_str().into())],
            ),
        })
    }
}

/// The section of a playlist row (musicindex ADR 0081 R-CURATOR-3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PlaylistBucket {
    /// "Playlists".
    Confirmed,
    /// "Links that disagree on the role".
    Conflict,
    /// "Claims".
    ListedOnly,
}

/// The section a row belongs to (ADR 0085 Decision 3), before it becomes a
/// [`PublisherPageSectionVm`]. Kept separate from [`PublisherPageAlbumVm`]
/// so a change to one row's shape never changes how a row is sorted into
/// its section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SectionBucket {
    /// "Albums and EPs" or "Singles", split by kind.
    Discography,
    /// "As <roles>".
    AsRoles,
    /// "Role from the release".
    OneSide,
    /// "Links that disagree on the role".
    Conflict,
    /// "Claims".
    ListedOnly,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// musicindex ADR 0081 R-CURATOR-1: curator is a known role between
    /// hosting and producer, with the word "Curator". A feed that is an
    /// artist and a curator has the label "Artist \u{b7} Curator" and the
    /// artist dot, because curator is not a first-class role (item 4).
    #[test]
    fn musicindex_adr_0081_curator_is_a_known_role_after_hosting() {
        assert_eq!(KnownRole::from_word("Curator"), Some(KnownRole::Curator));
        assert_eq!(
            known_roles(Some("producer, curator, hosting, sponsor")),
            vec![
                KnownRole::Hosting,
                KnownRole::Curator,
                KnownRole::Producer,
                KnownRole::Sponsor,
            ]
        );
        let roles = known_roles(Some("curator, artist"));
        assert_eq!(type_label(&roles), "Artist \u{b7} Curator");
        assert_eq!(header_role_for(roles[0]), HeaderRole::Artist);
        assert_eq!(
            header_role_for(KnownRole::Curator),
            HeaderRole::Curator,
            "musicindex ADR 0081 R-CURATOR-2: a curator feed has the curator dot"
        );
    }

    /// A playlist row of a `publisher_to_playlist` link.
    fn playlist(
        guid: &str,
        two_way: bool,
        agreement: Option<RoleAgreement>,
    ) -> PublisherPageAlbumFact {
        PublisherPageAlbumFact {
            feed_guid: Some(guid.to_owned()),
            title: Some(format!("Playlist {guid}")),
            two_way_validated: Some(two_way),
            role_agreement: agreement,
            role: Some("curator".to_owned()),
            ..PublisherPageAlbumFact::default()
        }
    }

    fn headings(vm: &PublisherPageVm) -> Vec<String> {
        vm.sections()
            .into_iter()
            .map(|section| section.heading)
            .collect()
    }

    /// ADR 0126 Decision 11.3: one-side playlists count, and conflicts have their own section.
    #[test]
    fn musicindex_adr_0081_curator_3_curator_only_feed_shows_playlists() {
        let vm = PublisherPageVm::new(PublisherPageFacts {
            playlists: vec![
                playlist("iam", true, Some(RoleAgreement::Both)),
                playlist("itdv", true, Some(RoleAgreement::OneSide)),
                playlist("clash", true, Some(RoleAgreement::Conflict)),
                playlist("one-way", false, Some(RoleAgreement::Both)),
            ],
            ..facts(vec![])
        });
        assert_eq!(
            headings(&vm),
            [
                PublisherPageVm::PLAYLISTS_HEADING.to_owned(),
                PublisherPageVm::CONFLICT_HEADING.to_owned(),
                PublisherPageVm::CLAIMS_HEADING.to_owned(),
            ]
        );
        assert_eq!(vm.sections()[0].rows.len(), 2);
        assert_eq!(vm.sections()[0].rows[1].feed_guid.as_deref(), Some("itdv"));
        assert_eq!(vm.sections()[1].rows[0].feed_guid.as_deref(), Some("clash"));
        assert_eq!(
            vm.sections()[1].note,
            Some(PublisherPageVm::conflict_note())
        );
        assert_eq!(vm.header_badge().word, "Curator");
        assert_eq!(vm.header_badge().role, HeaderRole::Curator);
    }

    /// musicindex ADR 0081 R-CURATOR-3 items 2, 4 and 5: a label with an
    /// agreed playlist link is "Label \u{b7} Curator", and the release
    /// sections come before "Playlists". A one-way playlist link gives no
    /// role.
    #[test]
    fn musicindex_adr_0081_curator_3_label_curator_releases_first() {
        let label_album = album_with_guid(
            "release",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let vm = PublisherPageVm::new(PublisherPageFacts {
            playlists: vec![playlist("list", true, Some(RoleAgreement::Both))],
            ..facts(vec![label_album.clone()])
        });
        assert_eq!(vm.header_badge().word, "Label \u{b7} Curator");
        let headings = headings(&vm);
        assert_eq!(
            headings.last().map(String::as_str),
            Some(PublisherPageVm::PLAYLISTS_HEADING)
        );
        assert!(
            headings.len() > 1,
            "the release section comes first: {headings:?}"
        );

        let one_way = PublisherPageVm::new(PublisherPageFacts {
            playlists: vec![playlist("list", false, Some(RoleAgreement::Both))],
            ..facts(vec![label_album])
        });
        assert_eq!(one_way.header_badge().word, "Label");
    }

    /// ADR 0124 Decision 6: a publisher row of a queued release shows
    /// "Queued", and its tap stops the download.
    #[test]
    fn adr_0124_publisher_row_reads_queued_release_and_stop_tap() {
        use crate::view_models::download_progress::{DownloadActivity, FeedKey};
        use crate::view_models::library::LibraryViewModel;
        let mut library = LibraryViewModel::new();
        let key = FeedKey::Guid("album-guid".into());
        library.set_download_activity(DownloadActivity {
            keys: std::collections::BTreeSet::from([key.clone()]),
            release_keys: std::collections::BTreeSet::from([key]),
            ..Default::default()
        });
        let mut row = PublisherPageVm::album_vm(&owned_album(), None);
        row.refresh_download_state(&library.search_lookup());
        assert_eq!(row.download_state.tooltip, "Queued");
        assert_eq!(
            row.download_state.tap,
            crate::view_models::release_download_state::DownloadTap::Stop
        );
    }

    /// Review correction F of 2026-10-21 (ADR 0084 task 031): the same
    /// release in two sections of one page gets two element ids. Thus its
    /// two rows have two menu ids, and one right-click opens one menu.
    #[test]
    fn adr_0084_release_row_actions_element_id_is_unique_for_each_section() {
        let row = PublisherPageVm::album_vm(&owned_album(), None);
        let albums = row.element_id("Albums and EPs");
        let matched = row.element_id("Matched by name");
        assert_ne!(albums, matched);
        assert_eq!(albums, "publisher-album:Albums and EPs:album-guid");
        let no_guid = PublisherPageAlbumVm {
            feed_guid: None,
            ..row
        };
        assert_ne!(
            no_guid.element_id("Albums and EPs"),
            no_guid.element_id("Matched by name")
        );
    }

    /// A named feed link: the album names this feed, with the given GUID,
    /// `album_names_as` and `role_agreement`.
    fn album_with_guid(
        guid: &str,
        album_names_as: Option<AlbumNamesAs>,
        role_agreement: Option<RoleAgreement>,
        role: Option<&str>,
    ) -> PublisherPageAlbumFact {
        PublisherPageAlbumFact {
            feed_guid: Some(guid.to_owned()),
            title: Some(format!("Album {guid}")),
            music_names_publisher: Some(true),
            album_names_as,
            role_agreement,
            role: role.map(str::to_owned),
            ..PublisherPageAlbumFact::default()
        }
    }

    /// A single owned album, GUID `album-guid`, with no stated section or
    /// role fact. Tests that do not exercise the sections use this.
    fn owned_album() -> PublisherPageAlbumFact {
        album_with_guid("album-guid", None, None, None)
    }

    fn facts(albums: Vec<PublisherPageAlbumFact>) -> PublisherPageFacts {
        PublisherPageFacts {
            publisher_feed_guid: "publisher-guid".into(),
            feed_title: Some("Feed Title".into()),
            albums,
            ..PublisherPageFacts::default()
        }
    }

    #[test]
    fn musicindex_link_uses_the_publisher_feed_guid() {
        let vm = PublisherPageVm::new(facts(vec![]));
        assert_eq!(
            vm.musicindex_url().as_deref(),
            Some("https://musicindex.org/#feed=publisher-guid")
        );
    }

    #[test]
    fn adr_0117_task_002_m5_publisher_vm_shows_podroll_and_funding_actions_in_order() {
        let vm = PublisherPageVm::new(PublisherPageFacts {
            funding_links: vec![FundingLink {
                url: "https://support.example/page".into(),
                label: Some("Support".into()),
            }],
            podroll_rows: vec![PodrollRowVm {
                title: "Recommended feed".into(),
                artist: Some("Artist".into()),
                image_url: None,
                open_feed_guid: Some("recommended-guid".into()),
            }],
            ..facts(vec![])
        });

        assert_eq!(
            vm.podroll().as_ref().map(|section| section.heading),
            Some("Recommended music")
        );
        assert_eq!(vm.podroll().map(|section| section.rows.len()), Some(1));
        assert!(matches!(
            vm.header_actions().as_slice(),
            [
                PublisherPageHeaderAction::Funding { url, label, tooltip, a11y_label },
                PublisherPageHeaderAction::MusicIndex(Some(index_url))
            ] if url == "https://support.example/page"
                && label == "Support"
                && tooltip == "Support link: Support - support.example"
                && a11y_label == "Open support link: Support - support.example"
                && index_url == "https://musicindex.org/#feed=publisher-guid"
        ));
    }

    /// Every album row in `sections`, flattened across every section, in
    /// the order the sections give them.
    fn flatten(sections: &[PublisherPageSectionVm]) -> Vec<PublisherPageAlbumVm> {
        sections
            .iter()
            .flat_map(|section| section.rows.iter().cloned())
            .collect()
    }

    /// R85-8-01: `level()` gives `Artist` for a row with `both` and
    /// `artist, producer`. A one-side `artist` row with rank 1 gives
    /// `UnverifiedArtist`. Only agreed `label` rows give `None`.
    #[test]
    fn adr_0085_feed_page_level_r85_8_01() {
        let mut agreed_artist = album_with_guid(
            "a1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("artist, producer"),
        );
        agreed_artist.two_way_validated = Some(true);
        let vm = PublisherPageVm::new(facts(vec![agreed_artist]));
        assert_eq!(vm.level(), FeedLevel::Artist);

        let mut one_side_artist_rank_one = album_with_guid(
            "a2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            Some("artist"),
        );
        one_side_artist_rank_one.two_way_validated = Some(true);
        one_side_artist_rank_one.named_rank = Some(1);
        let vm = PublisherPageVm::new(facts(vec![one_side_artist_rank_one]));
        assert_eq!(vm.level(), FeedLevel::UnverifiedArtist);

        let agreed_label = album_with_guid(
            "a3",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let vm = PublisherPageVm::new(facts(vec![agreed_label]));
        assert_eq!(vm.level(), FeedLevel::None);
    }

    /// Asserts the type label of a feed page, and that its title shows the
    /// same word (musicindex ADR 0102 R-WORD-3 item 6).
    fn assert_type_label(vm: &PublisherPageVm, role: HeaderRole, word: &str, confirmed: bool) {
        let badge = vm.header_badge();
        assert_eq!(
            badge,
            HeaderBadge {
                role,
                word: word.to_owned(),
                confirmed,
            }
        );
        assert_eq!(
            vm.frame_title(),
            word,
            "the title and the badge give one word"
        );
    }

    /// ADR 0085 Decision 7 and musicindex ADR 0102 R-WORD-7, one row of the
    /// rule for each case. A feed with the role artist and another role lists
    /// both. One role gives its own word. A word that is not known gives no
    /// role.
    #[test]
    fn adr_0033_r_word_3_item_1_artist_and_one_role_rows() {
        // An artist with another role: "Artist · Label", filled, artist color.
        let mut artist = album_with_guid(
            "a1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("artist"),
        );
        artist.two_way_validated = Some(true);
        let label = album_with_guid(
            "a2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        assert_type_label(
            &PublisherPageVm::new(facts(vec![artist, label])),
            HeaderRole::Artist,
            "Artist \u{b7} Label",
            true,
        );

        // One agreed role: its word and its color.
        let agreed_label = album_with_guid(
            "a3",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        assert_type_label(
            &PublisherPageVm::new(facts(vec![agreed_label])),
            HeaderRole::Label,
            "Label",
            true,
        );
        let agreed_producer = album_with_guid(
            "a4",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("producer"),
        );
        assert_type_label(
            &PublisherPageVm::new(facts(vec![agreed_producer])),
            HeaderRole::Producer,
            "Producer",
            true,
        );

        // One role that one side gives: its word, hollow (item 3).
        let mut one_sided_label = album_with_guid(
            "a5",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        one_sided_label.publisher_rel = Some("label".into());
        one_sided_label.named_rank = Some(2);
        assert_type_label(
            &PublisherPageVm::new(facts(vec![one_sided_label])),
            HeaderRole::Label,
            "Label",
            false,
        );

        // A word that is not known gives no role (musicindex ADR 0097
        // R-ROLE-4): "Publisher", hollow, because the named rank is 2.
        let mut unknown_role = album_with_guid(
            "a6",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        unknown_role.publisher_rel = Some("recordLabel".into());
        unknown_role.named_rank = Some(2);
        assert_type_label(
            &PublisherPageVm::new(facts(vec![unknown_role])),
            HeaderRole::Publisher,
            "Publisher",
            false,
        );
    }

    /// ADR 0085 Decision 7 and musicindex ADR 0102 R-WORD-7 item 1: two or
    /// more roles give each role in the sequence of ADR 0097 R-ROLE-1. The dot
    /// has the color of the first role. It is filled when both sides give it.
    #[test]
    fn adr_0033_r_word_3_item_1_two_roles_rows() {
        // Two roles, both agreed, no artist: "Label · Producer", filled.
        let agreed_label_again = album_with_guid(
            "b1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let agreed_producer_again = album_with_guid(
            "b2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("producer"),
        );
        assert_type_label(
            &PublisherPageVm::new(facts(vec![agreed_label_again, agreed_producer_again])),
            HeaderRole::Label,
            "Label \u{b7} Producer",
            true,
        );

        // Two roles, host agreed and producer one-sided: "Producer · Host".
        // The first role is one-sided, so the dot is hollow.
        let agreed_host = album_with_guid(
            "c1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("host"),
        );
        let mut one_sided_producer = album_with_guid(
            "c2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        one_sided_producer.publisher_rel = Some("producer".into());
        one_sided_producer.named_rank = Some(2);
        assert_type_label(
            &PublisherPageVm::new(facts(vec![agreed_host, one_sided_producer])),
            HeaderRole::Producer,
            "Producer \u{b7} Host",
            false,
        );

        // An artist that one side gives, with no link: "Artist", hollow.
        let mut one_sided_artist = album_with_guid(
            "d1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        one_sided_artist.publisher_rel = Some("artist".into());
        one_sided_artist.named_rank = Some(2);
        assert_type_label(
            &PublisherPageVm::new(facts(vec![one_sided_artist])),
            HeaderRole::Artist,
            "Artist",
            false,
        );
    }

    /// ADR 0085 Decision 7 and musicindex ADR 0102 R-WORD-7, ADR 0066
    /// R-ROLE-3 and R-WORD-8: the sides `label` and `label, recordLabel` give
    /// "Label" with a filled dot. The album side alone gives `producer`, so
    /// the label comes first and stays filled.
    #[test]
    fn adr_0085_decision_7_unknown_words_and_one_sided_roles_in_the_label() {
        for role in ["label", "label, recordLabel", "LABEL, recordLabel"] {
            let agreed = album_with_guid(
                "u1",
                Some(AlbumNamesAs::Publisher),
                Some(RoleAgreement::Both),
                Some(role),
            );
            assert_type_label(
                &PublisherPageVm::new(facts(vec![agreed])),
                HeaderRole::Label,
                "Label",
                true,
            );
        }
        let mut agreed = album_with_guid(
            "u2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        agreed.music_rel = Some("producer".into());
        assert_type_label(
            &PublisherPageVm::new(facts(vec![agreed])),
            HeaderRole::Label,
            "Label \u{b7} Producer",
            true,
        );
    }

    /// ADR 0085 Decision 7: a side that states `artist` and `label` gives
    /// "Artist · Label" with the artist color. The level Artist gives
    /// "Artist" first when no side states it.
    #[test]
    fn adr_0085_decision_7_artist_and_label_from_one_side_and_from_the_level() {
        let mut one_side = album_with_guid(
            "v1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        one_side.publisher_rel = Some("Label, ARTIST".into());
        one_side.named_rank = Some(2);
        assert_type_label(
            &PublisherPageVm::new(facts(vec![one_side])),
            HeaderRole::Artist,
            "Artist \u{b7} Label",
            false,
        );
        let mut level_artist = album_with_guid(
            "v2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("artist"),
        );
        level_artist.two_way_validated = Some(true);
        let mut other = album_with_guid(
            "v3",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        other.publisher_rel = Some("host".into());
        assert_type_label(
            &PublisherPageVm::new(facts(vec![level_artist, other])),
            HeaderRole::Artist,
            "Artist \u{b7} Host",
            true,
        );
    }

    /// Stophammer ADR 0049 §6: the header reads the two forms of a raw `rel`
    /// from one side.
    #[test]
    fn adr_0126_the_header_reads_the_two_rel_forms_of_one_side() {
        for (rel, role, word) in [
            ("artist label", HeaderRole::Artist, "Artist \u{b7} Label"),
            ("Record Label", HeaderRole::Label, "Label"),
            (
                "record label, zine",
                HeaderRole::Publisher,
                PublisherPageVm::frame_title_publisher(),
            ),
        ] {
            let mut one_side = album_with_guid(
                "w1",
                Some(AlbumNamesAs::Publisher),
                Some(RoleAgreement::OneSide),
                None,
            );
            one_side.music_rel = Some(rel.into());
            one_side.named_rank = Some(2);
            assert_type_label(
                &PublisherPageVm::new(facts(vec![one_side])),
                role,
                word,
                false,
            );
        }
    }

    /// musicindex ADR 0102 R-WORD-3 items 4 and 5, and ADR 0085 Decision 7: a
    /// feed with no role is "Publisher" when it is definitely not an artist,
    /// and "Feed" otherwise. Both are hollow, because no side gives a role.
    #[test]
    fn adr_0033_r_word_3_items_4_and_5_no_role_rows() {
        let mut named = album_with_guid("p1", Some(AlbumNamesAs::Publisher), None, None);
        named.named_rank = Some(2);
        assert_type_label(
            &PublisherPageVm::new(facts(vec![named])),
            HeaderRole::Publisher,
            "Publisher",
            false,
        );
        assert_type_label(
            &PublisherPageVm::new(facts(vec![owned_album()])),
            HeaderRole::Feed,
            "Feed",
            false,
        );
    }

    /// R85-8-02: `level()` gives `None` for a feed with rank 2 and no
    /// agreed row. A row with a null rank, and a rank 1 row that is not
    /// confirmed, also give `None`.
    #[test]
    fn adr_0085_feed_page_level_r85_8_02() {
        let mut rank_two = album_with_guid("a1", Some(AlbumNamesAs::Publisher), None, None);
        rank_two.two_way_validated = Some(true);
        rank_two.named_rank = Some(2);
        assert_eq!(
            PublisherPageVm::new(facts(vec![rank_two])).level(),
            FeedLevel::None
        );

        let mut null_rank = album_with_guid("a2", Some(AlbumNamesAs::Publisher), None, None);
        null_rank.two_way_validated = Some(true);
        assert_eq!(
            PublisherPageVm::new(facts(vec![null_rank])).level(),
            FeedLevel::None
        );

        let mut rank_one_unconfirmed =
            album_with_guid("a3", Some(AlbumNamesAs::Publisher), None, None);
        rank_one_unconfirmed.two_way_validated = Some(false);
        rank_one_unconfirmed.named_rank = Some(1);
        assert_eq!(
            PublisherPageVm::new(facts(vec![rank_one_unconfirmed])).level(),
            FeedLevel::None
        );
    }

    /// ADR 0126 Decision 11.3: Sir Libre Records has label, conflict and claim sections.
    /// The sections have 3, 3 and 1 rows, respectively.
    #[test]
    fn adr_0085_feed_page_sir_libre_records_sections_r85_8_03() {
        let mut albums = Vec::new();
        for index in 0..3 {
            albums.push(album_with_guid(
                &format!("agreed-{index}"),
                Some(AlbumNamesAs::Publisher),
                Some(RoleAgreement::Both),
                Some("label"),
            ));
        }
        for index in 0..3 {
            let mut conflict = album_with_guid(
                &format!("conflict-{index}"),
                Some(AlbumNamesAs::Publisher),
                Some(RoleAgreement::Conflict),
                None,
            );
            conflict.publisher_rel = Some("label".into());
            conflict.music_rel = Some("recordLabel".into());
            albums.push(conflict);
        }
        albums.push(album_with_guid("listed-only", None, None, None));

        let mut page_facts = facts(albums);
        page_facts.feed_title = Some("Sir Libre Records".into());
        let vm = PublisherPageVm::new(page_facts);

        let sections = vm.sections();
        assert_eq!(
            sections
                .iter()
                .map(|section| section.heading.clone())
                .collect::<Vec<_>>(),
            vec![
                "As label".to_owned(),
                "Links that disagree on the role".to_owned(),
                "Claims".to_owned(),
            ]
        );
        assert_eq!(sections[0].rows.len(), 3);
        assert_eq!(sections[1].rows.len(), 3);
        assert_eq!(sections[2].rows.len(), 1);
        assert!(
            sections[1].rows.iter().all(|row| row.detail_line.is_some()),
            "each Links that disagree on the role row exposes a detail line"
        );
        assert!(vm
            .header_facts()
            .iter()
            .all(|fact| fact.label != PublisherPageVm::level_label()));
    }

    /// R85-8-04: agreed sets `label` and `label, producer` give two
    /// sections, "As label" and "As label and producer". An agreed
    /// `recordLabel` has no known role (musicindex ADR 0097 R-ROLE-4 and
    /// R-ROLE-6 item 2), so it gives no "As" heading. Its release is in the
    /// discography, as a release with no stated role (Decision 3).
    #[test]
    fn adr_0085_feed_page_as_roles_split_by_role_set_r85_8_04() {
        let label = album_with_guid(
            "a1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let label_producer = album_with_guid(
            "a2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label, producer"),
        );
        let vm = PublisherPageVm::new(facts(vec![label, label_producer]));
        let headings: Vec<String> = vm
            .sections()
            .into_iter()
            .map(|section| section.heading)
            .collect();
        assert_eq!(
            headings,
            vec!["As label".to_owned(), "As label and producer".to_owned()]
        );

        let record_label = album_with_guid(
            "a3",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("recordLabel"),
        );
        let label_again = album_with_guid(
            "a4",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let vm = PublisherPageVm::new(facts(vec![record_label, label_again]));
        let headings: Vec<String> = vm
            .sections()
            .into_iter()
            .map(|section| section.heading)
            .collect();
        assert_eq!(
            headings,
            vec![
                PublisherPageVm::ALBUMS_AND_EPS_HEADING.to_owned(),
                "As label".to_owned()
            ],
            "ADR 0085 Decision 3, musicindex ADR 0097 R-ROLE-6: recordLabel gives no As heading"
        );
    }

    /// musicindex ADR 0097 R-ROLE-6 items 1, 2, 4 and 5: the "Roles" fact
    /// and the "As" heading list only the known roles, in the R-ROLE-1
    /// sequence. The fact joins with ", " and the heading joins with "and".
    /// No "Roles" fact shows when no known role stays.
    #[test]
    fn adr_0085_r_role_6_roles_fact_and_heading_use_known_roles() {
        let album = album_with_guid(
            "a1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("host, recordLabel, PRODUCER"),
        );
        let vm = PublisherPageVm::new(facts(vec![album]));
        let roles_fact = vm
            .header_facts()
            .into_iter()
            .find(|fact| fact.label == PublisherPageVm::roles_label())
            .map(|fact| fact.value);
        assert_eq!(
            roles_fact.as_deref(),
            Some("Producer, Host"),
            "ADR 0085, musicindex ADR 0097 R-ROLE-6: known roles in R-ROLE-1 sequence"
        );
        let headings: Vec<String> = vm
            .sections()
            .into_iter()
            .map(|section| section.heading)
            .collect();
        assert_eq!(headings, vec!["As producer and host".to_owned()]);

        let unknown = album_with_guid(
            "a2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("recordLabel"),
        );
        let vm = PublisherPageVm::new(facts(vec![unknown]));
        assert!(
            vm.header_facts()
                .iter()
                .all(|fact| fact.label != PublisherPageVm::roles_label()),
            "musicindex ADR 0097 R-ROLE-6 item 2: no Roles fact without a known role"
        );
    }

    /// R85-8-05: a discography with two albums and one single gives
    /// "Albums and EPs" with 2 rows, then "Singles" with 1 row. An Index
    /// row with `remote_episode_count` 1 is a Single, and a null count
    /// gives an Album.
    #[test]
    fn adr_0085_feed_page_discography_kind_split_r85_8_05() {
        let mut album_one = album_with_guid("album-1", Some(AlbumNamesAs::Publisher), None, None);
        album_one.track_count = Some(8);
        let mut album_two = album_with_guid("album-2", Some(AlbumNamesAs::Publisher), None, None);
        album_two.track_count = None;
        let mut single = album_with_guid("single-1", Some(AlbumNamesAs::Publisher), None, None);
        single.track_count = Some(1);

        let vm = PublisherPageVm::new(facts(vec![album_one, album_two, single]));
        let sections = vm.sections();

        assert_eq!(sections[0].heading, PublisherPageVm::ALBUMS_AND_EPS_HEADING);
        assert_eq!(sections[0].rows.len(), 2);
        assert_eq!(sections[1].heading, PublisherPageVm::SINGLES_HEADING);
        assert_eq!(sections[1].rows.len(), 1);
        assert_eq!(sections[1].rows[0].feed_guid.as_deref(), Some("single-1"));
    }

    /// ADR 0126 Decision 11.3: one-side and conflict rows keep the stated-sides detail.
    #[test]
    fn adr_0085_feed_page_role_line_only_on_role_not_confirmed_r85_8_06() {
        let mut one_side = album_with_guid(
            "one-side",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        one_side.music_rel = Some("label".into());
        let discography = album_with_guid("disc", Some(AlbumNamesAs::Publisher), None, None);

        let conflict = album_with_guid(
            "conflict",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Conflict),
            None,
        );
        let unknown = album_with_guid(
            "unknown",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Unknown("future".to_owned())),
            None,
        );
        let mut page_facts = facts(vec![one_side, discography, conflict, unknown]);
        page_facts.feed_title = Some("Sir Libre Records".into());
        let vm = PublisherPageVm::new(page_facts);
        let sections = vm.sections();
        assert_eq!(
            headings(&vm),
            [
                PublisherPageVm::ALBUMS_AND_EPS_HEADING,
                PublisherPageVm::ROLE_FROM_RELEASE_HEADING,
                PublisherPageVm::CONFLICT_HEADING
            ]
        );
        assert_eq!(sections[2].note, Some(PublisherPageVm::conflict_note()));
        assert_eq!(sections[2].rows.len(), 2);
        assert_eq!(sections[2].rows[0].feed_guid.as_deref(), Some("conflict"));
        assert!(sections[2].rows.iter().all(|row| row.detail_line.is_some()));

        let one_side_section = sections
            .iter()
            .find(|section| section.heading == PublisherPageVm::ROLE_FROM_RELEASE_HEADING)
            .expect("a one-side row has its own section");
        assert_eq!(
            one_side_section.rows[0].detail_line.as_deref(),
            Some("The album: label \u{b7} Sir Libre Records: no role")
        );
        let discography_section = sections
            .iter()
            .find(|section| section.heading == PublisherPageVm::ALBUMS_AND_EPS_HEADING)
            .expect("a null role_agreement row joins the discography");
        assert_eq!(discography_section.rows[0].detail_line, None);
    }

    /// R85-8-07: an empty section is absent, and each release appears one
    /// time.
    #[test]
    fn adr_0085_feed_page_empty_section_absent_and_once_r85_8_07() {
        let agreed = album_with_guid(
            "a1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("artist"),
        );
        let vm = PublisherPageVm::new(facts(vec![agreed]));
        let sections = vm.sections();
        assert_eq!(sections.len(), 1, "every other section is empty, so absent");
        assert_eq!(flatten(&sections).len(), 1, "the album appears one time");
    }

    /// R85-8-08: the Library context and the Index context give the same
    /// sections for the same facts. A release in the Library list and the
    /// other list appears one time, with "In Library".
    #[test]
    fn adr_0085_feed_page_same_sections_both_contexts_r85_8_08() {
        let mut in_library = album_with_guid("local", Some(AlbumNamesAs::Publisher), None, None);
        in_library.in_library = true;
        let not_in_library = album_with_guid("remote", Some(AlbumNamesAs::Publisher), None, None);

        let vm = PublisherPageVm::new(facts(vec![in_library, not_in_library]));
        let rows = flatten(&vm.sections());
        assert_eq!(rows.len(), 2, "the release appears one time in each list");
        let local_row = rows
            .iter()
            .find(|row| row.feed_guid.as_deref() == Some("local"))
            .expect("the local row stays");
        assert!(local_row.in_library);
        let remote_row = rows
            .iter()
            .find(|row| row.feed_guid.as_deref() == Some("remote"))
            .expect("the remote row stays");
        assert!(!remote_row.in_library);
    }

    /// R85-8-09: a `MusicIndex` failure keeps the Library rows in their
    /// sections and gives the report.
    #[test]
    fn adr_0085_feed_page_failure_keeps_library_rows_r85_8_09() {
        let mut album = owned_album();
        album.in_library = true;
        let mut page_facts = facts(vec![album]);
        page_facts.other_albums_failure = Some("HTTP 503 from /v1/feeds/p".into());
        let vm = PublisherPageVm::new(page_facts);

        assert_eq!(flatten(&vm.sections()).len(), 1, "the Library row stays");
        assert_eq!(
            vm.other_albums_status(),
            OtherAlbumsStatus::Unavailable {
                report: OtherAlbumsStatus::unavailable_report(),
                detail: "HTTP 503 from /v1/feeds/p".into(),
            },
            "the report comes first, and the transport detail follows it"
        );
    }

    /// R85-8-14: `frame_title()` gives "Artist" for the `HeyCitizen` and
    /// DETOX facts, and "Label" for the Sir Libre Records facts. A feed
    /// with rank 2 rows and no stated role gives "Publisher". A null rank
    /// gives "Feed", and so does a rank 2 row with a one-side `artist`
    /// role.
    #[test]
    fn adr_0085_feed_page_frame_title_r85_8_14() {
        let mut hey_citizen = album_with_guid(
            "a1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("artist"),
        );
        hey_citizen.two_way_validated = Some(true);
        assert_eq!(
            PublisherPageVm::new(facts(vec![hey_citizen])).frame_title(),
            "Artist"
        );

        let mut detox = album_with_guid("a2", Some(AlbumNamesAs::Publisher), None, None);
        detox.two_way_validated = Some(true);
        detox.named_rank = Some(1);
        assert_eq!(
            PublisherPageVm::new(facts(vec![detox])).frame_title(),
            "Artist"
        );

        let mut page_facts = facts(vec![album_with_guid(
            "a3",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        )]);
        page_facts.feed_title = Some("Sir Libre Records".into());
        assert_eq!(PublisherPageVm::new(page_facts).frame_title(), "Label");

        let mut rank_two = album_with_guid("a4", Some(AlbumNamesAs::Publisher), None, None);
        rank_two.named_rank = Some(2);
        assert_eq!(
            PublisherPageVm::new(facts(vec![rank_two])).frame_title(),
            "Publisher"
        );

        let mut null_rank = album_with_guid("a5", Some(AlbumNamesAs::Publisher), None, None);
        null_rank.named_rank = None;
        assert_eq!(
            PublisherPageVm::new(facts(vec![null_rank])).frame_title(),
            "Feed"
        );

        let mut one_side_artist_rank_two = album_with_guid(
            "a6",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::OneSide),
            None,
        );
        one_side_artist_rank_two.publisher_rel = Some("artist".into());
        one_side_artist_rank_two.named_rank = Some(2);
        // musicindex ADR 0102 R-WORD-3 item 1: a stated role `artist` gives the
        // word "Artist". Item 3: one side gives it, so the dot is hollow.
        assert_eq!(
            PublisherPageVm::new(facts(vec![one_side_artist_rank_two])).frame_title(),
            "Artist"
        );
    }

    /// R85-8-15: each release row with a feed GUID exposes an available
    /// open action with the release key of that GUID and an accessibility
    /// label. A row with no feed GUID exposes an unavailable action.
    #[test]
    fn adr_0085_feed_page_open_action_r85_8_15() {
        let with_guid = album_with_guid("album-1", Some(AlbumNamesAs::Publisher), None, None);
        let mut without_guid =
            album_with_guid("no-guid", Some(AlbumNamesAs::Publisher), None, None);
        without_guid.feed_guid = None;
        let vm = PublisherPageVm::new(facts(vec![with_guid, without_guid]));
        let rows = flatten(&vm.sections());

        let available = rows
            .iter()
            .find(|row| row.feed_guid.as_deref() == Some("album-1"))
            .expect("the row with a GUID stays");
        let open = available
            .open
            .as_ref()
            .expect("the action must be available");
        assert_eq!(open.key, ReleaseKey::from_index_feed_guid("album-1"));
        assert_eq!(open.a11y_label, "Open the release Album album-1");

        let unavailable = rows
            .iter()
            .find(|row| row.feed_guid.is_none())
            .expect("the row with no GUID stays");
        assert!(
            unavailable.open.is_none(),
            "a row with no feed GUID has an unavailable action"
        );
    }

    /// R85-8-16: the Index facts carry `image_url` of the feed response as
    /// `feed_image_url`, and the view model exposes it for the header.
    #[test]
    fn adr_0085_feed_page_header_image_url_r85_8_16() {
        let mut page_facts = facts(vec![]);
        page_facts.feed_image_url = Some("https://example.test/feed.jpg".into());
        let vm = PublisherPageVm::new(page_facts);
        assert_eq!(
            vm.header_image_url(),
            Some("https://example.test/feed.jpg".to_owned())
        );

        let vm = PublisherPageVm::new(facts(vec![]));
        assert_eq!(vm.header_image_url(), None);
    }

    /// R11-05 (ADR 0084 Decision 12): the channel image of the feed is the
    /// provided image, and the first four album images are its fallback.
    #[test]
    fn adr_0084_logo_frame_r11_05_feed_page_art() {
        let albums: Vec<_> = ["d", "a", "c", "b", "e"]
            .into_iter()
            .map(|name| {
                let mut album = owned_album();
                album.image_url = Some(format!("https://example.test/{name}.png"));
                album
            })
            .collect();
        let mosaic = CollectionArtVm::Mosaic(
            ["a", "b", "c", "d"].map(|name| format!("https://example.test/{name}.png")),
        );

        let vm = PublisherPageVm::new(facts(albums.clone()));
        assert_eq!(vm.collection_art(), mosaic);

        let mut page_facts = facts(albums);
        page_facts.feed_image_url = Some("https://example.test/feed.jpg".into());
        let vm = PublisherPageVm::new(page_facts);
        assert_eq!(
            vm.collection_art(),
            CollectionArtVm::ProvidedImage {
                url: "https://example.test/feed.jpg".to_owned(),
                fallback: Box::new(mosaic),
            }
        );
    }

    /// R3-09: an owned album with `publisher_lists_music = false` or an
    /// unresolved link gets the "Not listed" mark.
    #[test]
    fn adr_0077_publisher_page_not_listed_mark_on_owned_albums() {
        let mut not_listed = owned_album();
        not_listed.publisher_lists_music = Some(false);
        let mut unresolved = album_with_guid("album-guid", None, None, None);
        unresolved.publisher_link_resolution = Some(PublisherLinkResolution::Unresolved);
        let mut listed = album_with_guid("album-guid", None, None, None);
        listed.publisher_lists_music = Some(true);
        let vm = PublisherPageVm::new(facts(vec![not_listed, unresolved, listed]));

        let albums = flatten(&vm.sections());
        assert!(albums[0].not_listed);
        assert!(albums[1].not_listed);
        assert!(!albums[2].not_listed);
    }

    /// R3-10: a feed without a title exposes its GUID and "No title".
    #[test]
    fn adr_0077_publisher_page_missing_title_exposes_guid_and_no_title_label() {
        let mut page_facts = facts(vec![]);
        page_facts.feed_title = None;
        let vm = PublisherPageVm::new(page_facts);
        assert_eq!(
            vm.title(),
            TitleDisplay::Missing("publisher-guid".to_owned())
        );
        assert_eq!(TitleDisplay::missing_label(), "No title");
    }

    /// R3-14: an album entry with a null `remote_feed_title` exposes its
    /// GUID and "No title". A null `remote_release_artist` exposes no
    /// artist value.
    #[test]
    fn adr_0077_publisher_page_null_album_title_and_artist_expose_no_placeholder() {
        let mut album = owned_album();
        album.title = None;
        album.artist = None;
        let vm = PublisherPageVm::new(facts(vec![album]));

        let albums = flatten(&vm.sections());
        assert_eq!(albums[0].title, TitleDisplay::Missing("album-guid".into()));
        assert_eq!(albums[0].artist, None);
    }

    /// R4-04: the page title text is the view model title, from the feed's
    /// own `<title>`.
    #[test]
    fn adr_0077_publisher_navigation_title_text_uses_stated_title() {
        let vm = PublisherPageVm::new(facts(vec![]));
        assert_eq!(vm.title_text(), "Feed Title");
    }

    /// R4-04: a feed without a title shows its GUID as its title text, the
    /// same value `title` gives for the page.
    #[test]
    fn adr_0077_publisher_navigation_title_text_falls_back_to_guid() {
        let mut page_facts = facts(vec![]);
        page_facts.feed_title = None;
        let vm = PublisherPageVm::new(page_facts);
        assert_eq!(vm.title_text(), "publisher-guid");
    }

    /// Packet 004: a feed without a title adds a "Title" row naming the
    /// missing-title label. The screen writes no such text.
    #[test]
    fn adr_0077_publisher_navigation_header_facts_name_a_missing_title() {
        let mut page_facts = facts(vec![]);
        page_facts.feed_title = None;
        let vm = PublisherPageVm::new(page_facts);

        let header_facts = vm.header_facts();

        let title_row = header_facts
            .iter()
            .find(|fact| fact.label == PublisherPageVm::title_label())
            .expect("a missing title adds a Title row");
        assert_eq!(title_row.value, TitleDisplay::missing_label());
    }

    /// Packet 004: the confirmed artist count header fact names the count
    /// as derived, and lists the artist names.
    #[test]
    fn adr_0077_publisher_navigation_header_facts_name_the_count_as_derived() {
        let mut page_facts = facts(vec![owned_album()]);
        page_facts.confirmed_release_artist_count = Some(2);
        page_facts.confirmed_release_artists = vec!["A".into(), "B".into()];
        let vm = PublisherPageVm::new(page_facts);

        let header_facts = vm.header_facts();

        let artists_row = header_facts
            .iter()
            .find(|fact| fact.label == PublisherPageVm::confirmed_artists_label())
            .expect("a confirmed count adds an artist row");
        assert!(artists_row.value.contains('2'));
        assert!(artists_row.value.contains("Derived from album credits"));
        assert!(artists_row.value.contains("A, B"));
    }

    /// Packet 004, R4-05: an album artist's display text names its stored
    /// owner as supporting text. A missing source shows the name alone.
    #[test]
    fn adr_0077_publisher_navigation_album_artist_display_text_names_its_source() {
        let with_source = AlbumArtistDisplay {
            name: "Stored Artist".into(),
            source: Some("channel".into()),
        };
        assert_eq!(with_source.display_text(), "Stored Artist (channel)");

        let without_source = AlbumArtistDisplay {
            name: "Stored Artist".into(),
            source: None,
        };
        assert_eq!(without_source.display_text(), "Stored Artist");
    }

    /// Packet 004: a `Failed` load display gives a report first, and its
    /// technical detail separately, the same order as `OtherAlbumsStatus`.
    #[test]
    fn adr_0077_publisher_navigation_load_display_failed_separates_report_and_detail() {
        let display = PublisherPageLoadDisplay::failed("HTTP 503 from /v1/feeds/p");

        assert_eq!(
            display,
            PublisherPageLoadDisplay::Failed {
                report: PublisherPageLoadDisplay::failed_report(),
                detail: "HTTP 503 from /v1/feeds/p".into(),
            },
            "the report comes first, and the transport detail follows it, apart from it"
        );
    }

    /// Packet 004: the loading and empty displays give fixed, view-model
    /// owned text. The app layer builds neither string.
    #[test]
    fn adr_0077_publisher_navigation_load_display_loading_and_empty_text() {
        let loading = PublisherPageLoadDisplay::loading(PublisherPageContext::Library, "p-guid");
        assert_eq!(
            loading,
            PublisherPageLoadDisplay::Loading {
                message: "Loading the Library feed page p-guid...".into(),
            }
        );

        assert_eq!(
            PublisherPageLoadDisplay::empty(),
            PublisherPageLoadDisplay::Empty {
                message: PublisherPageLoadDisplay::empty_message().to_owned(),
            }
        );
    }

    /// Orchestrator fix 5: the view model gathers every album's artwork URL,
    /// once each, so the app layer can resolve every image through the
    /// shared thumbnail path. An album with no artwork URL contributes none.
    #[test]
    fn adr_0077_publisher_navigation_album_image_urls_are_gathered_once_each() {
        let mut with_art = owned_album();
        with_art.image_url = Some("https://example.test/a.png".into());
        let mut duplicate_art = owned_album();
        duplicate_art.image_url = Some("https://example.test/a.png".into());
        let mut no_art = owned_album();
        no_art.image_url = None;

        let vm = PublisherPageVm::new(facts(vec![with_art, duplicate_art, no_art]));

        assert_eq!(
            vm.album_image_urls(),
            vec!["https://example.test/a.png".to_string()]
        );
    }

    /// R82-2-07: a `co_credited_feeds` entry gives a shared releases
    /// row with its title, its roles, its album count, and an action that
    /// opens its feed page, with no "publisher" text (ADR 0085 Decision
    /// 1).
    #[test]
    fn adr_0082_role_groups_shares_albums_with_entry_gives_title_roles_count_and_action() {
        let mut page_facts = facts(vec![]);
        page_facts.co_credited_feeds = vec![CoCreditedFeedFact {
            feed_guid: Some("other-feed".into()),
            title: Some("Other Label".into()),
            roles: vec!["artist".into(), "label".into()],
            album_count: Some(3),
        }];
        let vm = PublisherPageVm::new(page_facts);

        let entries = vm.shares_albums_with();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, TitleDisplay::Stated("Other Label".into()));
        assert_eq!(
            entries[0].roles,
            vec!["artist".to_owned(), "label".to_owned()]
        );
        assert_eq!(entries[0].album_count, Some(3));
        assert_eq!(entries[0].publisher_feed_guid, "other-feed");
        assert!(entries[0].a11y_label.contains("Other Label"));
        assert!(
            !entries[0].a11y_label.to_lowercase().contains("publisher"),
            "ADR 0085 Decision 1: the a11y label must not name the feed publisher"
        );
        assert_eq!(
            entries[0].count_and_roles_text(),
            "3 shared releases \u{b7} releases give rel=\"artist label\""
        );
    }

    /// Orchestrator review: the view model must not invent a count. When
    /// the response states no `album_count`, the entry carries `None`, and
    /// its text shows the roles alone, with no count.
    #[test]
    fn adr_0082_role_groups_missing_count_shows_no_count() {
        let mut page_facts = facts(vec![]);
        page_facts.co_credited_feeds = vec![CoCreditedFeedFact {
            feed_guid: Some("other-feed".into()),
            title: Some("Other Label".into()),
            roles: vec!["artist".into()],
            album_count: None,
        }];
        let vm = PublisherPageVm::new(page_facts);

        let entries = vm.shares_albums_with();

        assert_eq!(
            entries[0].album_count, None,
            "the view model invents no count"
        );
        assert_eq!(
            entries[0].count_and_roles_text(),
            "releases give rel=\"artist\"",
            "an absent count shows the roles alone"
        );
    }

    fn co_credited(roles: &[&str], album_count: Option<i64>) -> CoCreditedFeedVm {
        let mut page_facts = facts(vec![]);
        page_facts.co_credited_feeds = vec![CoCreditedFeedFact {
            feed_guid: Some("other-feed".into()),
            title: Some("Other Label".into()),
            roles: roles.iter().map(|role| (*role).to_owned()).collect(),
            album_count,
        }];
        PublisherPageVm::new(page_facts)
            .shares_albums_with()
            .remove(0)
    }

    /// musicindex ADR 0085 R-WORD-10 item 1: the heading follows the kind
    /// of the page.
    #[test]
    fn musicindex_adr_0085_r_word_10_heading_follows_page_kind() {
        let label = album_with_guid(
            "w1",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let artist = album_with_guid(
            "w2",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("artist"),
        );
        let label_vm = PublisherPageVm::new(facts(vec![label]));
        assert_eq!(label_vm.header_badge().role, HeaderRole::Label);
        assert_eq!(
            label_vm.shared_releases_heading(),
            "Artists on these releases",
            "musicindex ADR 0085 R-WORD-10 item 1: a label page names the artists"
        );
        let artist_vm = PublisherPageVm::new(facts(vec![artist]));
        assert_eq!(artist_vm.header_badge().role, HeaderRole::Artist);
        assert_eq!(
            artist_vm.shared_releases_heading(),
            "Labels and other feeds",
            "musicindex ADR 0085 R-WORD-10 item 1: an artist page names labels"
        );
        let other_vm = PublisherPageVm::new(facts(vec![]));
        assert!(!matches!(
            other_vm.header_badge().role,
            HeaderRole::Label | HeaderRole::Artist
        ));
        assert_eq!(
            other_vm.shared_releases_heading(),
            "Shares releases with",
            "musicindex ADR 0085 R-WORD-10 item 1: each other page keeps the old heading"
        );
    }

    /// musicindex ADR 0085 R-WORD-10 item 2: the note below the heading.
    #[test]
    fn musicindex_adr_0085_r_word_10_note_text() {
        assert_eq!(
            PublisherPageVm::shared_releases_note(),
            "The same release names each feed here and this feed. The two feeds of each link confirm it.",
            "musicindex ADR 0085 R-WORD-10 item 2"
        );
    }

    /// musicindex ADR 0085 R-WORD-10 item 3: the four row text cases.
    #[test]
    fn musicindex_adr_0085_r_word_10_row_text_cases() {
        assert_eq!(
            co_credited(&["artist", "label"], Some(3)).count_and_roles_text(),
            "3 shared releases \u{b7} releases give rel=\"artist label\"",
            "musicindex ADR 0085 R-WORD-10 item 3: a count and roles"
        );
        assert_eq!(
            co_credited(&[], Some(1)).count_and_roles_text(),
            "1 shared release",
            "musicindex ADR 0085 R-WORD-10 item 3: a count and no roles"
        );
        assert_eq!(
            co_credited(&["artist"], None).count_and_roles_text(),
            "releases give rel=\"artist\"",
            "musicindex ADR 0085 R-WORD-10 item 3: roles and no count"
        );
        assert_eq!(
            co_credited(&[], None).count_and_roles_text(),
            "No stated role",
            "musicindex ADR 0085 R-WORD-10 item 3: neither keeps the old text"
        );
    }

    #[test]
    fn adr_0162_shared_release_messages_format_each_count() {
        for (count, expected) in [
            (0, "0 shared releases"),
            (1, "1 shared release"),
            (2, "2 shared releases"),
            (1_000, "1,000 shared releases"),
        ] {
            assert_eq!(
                co_credited(&[], Some(count)).count_and_roles_text(),
                expected
            );
        }
        for (count, expected) in [
            (0, "0 shared releases · releases give rel=\"artist label\""),
            (1, "1 shared release · releases give rel=\"artist label\""),
            (2, "2 shared releases · releases give rel=\"artist label\""),
        ] {
            assert_eq!(
                co_credited(&["artist", "label"], Some(count)).count_and_roles_text(),
                expected
            );
        }
    }

    #[test]
    fn adr_0162_derived_artist_messages_format_each_count() {
        for (count, count_only, with_names) in [
            (
                0,
                "0 — Derived from album credits",
                "0 — Derived from album credits (Ada, Bea)",
            ),
            (
                1,
                "1 — Derived from album credits",
                "1 — Derived from album credits (Ada, Bea)",
            ),
            (
                2,
                "2 — Derived from album credits",
                "2 — Derived from album credits (Ada, Bea)",
            ),
        ] {
            let mut fact = DerivedArtistCount {
                count,
                names: vec![],
            };
            assert_eq!(fact.display_text(), count_only);
            fact.names = vec!["Ada".into(), "Bea".into()];
            assert_eq!(fact.display_text(), with_names);
        }
    }

    #[test]
    fn adr_0162_section_keys_keep_the_english_headings() {
        for expected in [
            "Albums and EPs",
            "Singles",
            "Matched by name",
            "Playlists",
            "Role from the release",
            "Links that disagree on the role",
            "Claims",
            "As label and producer",
        ] {
            let section = PublisherPageSectionVm {
                heading: expected.to_owned(),
                note: None,
                rows: vec![],
                status: None,
                controls: None,
                view: ListView::Rows,
            };
            assert_eq!(section.display_heading(), expected);
        }
    }

    /// R82-2-07: the section is absent (the view model gives an empty
    /// list) when `co_credited_feeds` is empty.
    #[test]
    fn adr_0082_role_groups_shares_albums_with_is_empty_without_co_credited_feeds() {
        let vm = PublisherPageVm::new(facts(vec![]));
        assert!(vm.shares_albums_with().is_empty());
    }

    /// An entry with no feed GUID has no page to open, so it is dropped.
    #[test]
    fn adr_0082_role_groups_shares_albums_with_drops_an_entry_with_no_feed_guid() {
        let mut page_facts = facts(vec![]);
        page_facts.co_credited_feeds = vec![CoCreditedFeedFact {
            feed_guid: None,
            title: Some("No GUID".into()),
            roles: vec![],
            album_count: Some(1),
        }];
        let vm = PublisherPageVm::new(page_facts);
        assert!(vm.shares_albums_with().is_empty());
    }

    /// R7-02 (ADR 0077 Task 007, Stophammer ADR 0061): confirmed 1 and
    /// unconfirmed 0 give two header facts, with the confirmed name and
    /// both counts.
    #[test]
    fn adr_0077_confirmed_artists_two_facts_show_confirmed_and_unconfirmed_counts() {
        let mut page_facts = facts(vec![]);
        page_facts.confirmed_release_artist_count = Some(1);
        page_facts.confirmed_release_artists = vec!["Official DETOX Music".into()];
        page_facts.unconfirmed_release_artist_count = Some(0);
        let vm = PublisherPageVm::new(page_facts);

        let header_facts = vm.header_facts();
        let confirmed = header_facts
            .iter()
            .find(|fact| fact.label == PublisherPageVm::confirmed_artists_label())
            .expect("a confirmed count adds a header fact");
        assert!(confirmed.value.contains('1'));
        assert!(confirmed.value.contains("Official DETOX Music"));

        let unconfirmed = header_facts
            .iter()
            .find(|fact| fact.label == PublisherPageVm::unconfirmed_artists_label())
            .expect("an unconfirmed count of 0 still adds a header fact");
        assert!(unconfirmed.value.contains('0'));
    }

    /// R7-03: confirmed 0 and unconfirmed 33 give two header facts with
    /// those counts, and the unconfirmed fact lists the unconfirmed names.
    #[test]
    fn adr_0077_confirmed_artists_unconfirmed_names_show_when_confirmed_is_zero() {
        let mut page_facts = facts(vec![]);
        page_facts.confirmed_release_artist_count = Some(0);
        page_facts.unconfirmed_release_artist_count = Some(33);
        page_facts.unconfirmed_release_artists = vec!["Artist One".into(), "Artist Two".into()];
        let vm = PublisherPageVm::new(page_facts);

        let header_facts = vm.header_facts();
        let confirmed = header_facts
            .iter()
            .find(|fact| fact.label == PublisherPageVm::confirmed_artists_label())
            .expect("a confirmed count of 0 still adds a header fact");
        assert!(confirmed.value.contains('0'));

        let unconfirmed = header_facts
            .iter()
            .find(|fact| fact.label == PublisherPageVm::unconfirmed_artists_label())
            .expect("an unconfirmed count adds a header fact");
        assert!(unconfirmed.value.contains("33"));
        assert!(unconfirmed.value.contains("Artist One"));
        assert!(unconfirmed.value.contains("Artist Two"));
    }

    /// R7-04: facts with none of the four fields give no artist fact.
    /// `PublisherPageFacts` holds no other artist count, so no fallback can
    /// supply one.
    #[test]
    fn adr_0077_confirmed_artists_absent_fields_give_no_artist_fact() {
        let page_facts = facts(vec![owned_album()]);
        let vm = PublisherPageVm::new(page_facts);

        let header_facts = vm.header_facts();
        assert!(
            header_facts.iter().all(|fact| fact.label
                != PublisherPageVm::confirmed_artists_label()
                && fact.label != PublisherPageVm::unconfirmed_artists_label()),
            "an absent confirmed and unconfirmed count must add no artist fact"
        );
    }

    /// M4 (ADR 0101 Decision 4, task 002): a feed page takes its own image
    /// first, and else the album covers. A label feed has the label color.
    /// Each other feed has the artist color.
    #[test]
    fn adr_0101_header_glow_m4_feed_page_glow() {
        let mut with_cover = owned_album();
        with_cover.image_url = Some("https://example.test/album.jpg".into());

        let own = PublisherPageVm::new(PublisherPageFacts {
            feed_image_url: Some("https://example.test/feed.jpg".into()),
            ..facts(vec![with_cover.clone()])
        })
        .header_glow();
        assert_eq!(own.urls, vec!["https://example.test/feed.jpg"]);

        let covers = PublisherPageVm::new(facts(vec![with_cover])).header_glow();
        assert_eq!(covers.urls, vec!["https://example.test/album.jpg"]);
        assert_eq!(covers.entity, GlowEntity::Artist);

        let none = PublisherPageVm::new(facts(vec![owned_album()])).header_glow();
        assert!(none.urls.is_empty(), "no image gives the entity color");

        // Task 002 corrections 5, 6 and 10: the covers come in the sequence
        // of the mosaic, which is the sorted sequence of `album_image_urls`.
        // The own image has them as its fallback, and the page has a scope.
        let album = |url: &str| {
            let mut album = owned_album();
            album.image_url = Some(url.to_owned());
            album
        };
        let vm = PublisherPageVm::new(facts(vec![
            album("https://example.test/b.jpg"),
            album("https://example.test/a.jpg"),
        ]));
        let glow = vm.header_glow();
        assert_eq!(glow.urls, vm.album_image_urls());
        assert_eq!(
            glow.urls,
            vec!["https://example.test/a.jpg", "https://example.test/b.jpg"]
        );
        assert!(glow.scope.is_some());
        let with_own = PublisherPageVm::new(PublisherPageFacts {
            feed_image_url: Some("https://example.test/feed.jpg".into()),
            ..facts(vec![
                album("https://example.test/b.jpg"),
                album("https://example.test/a.jpg"),
            ])
        })
        .header_glow();
        assert_eq!(with_own.fallback_urls, glow.urls);

        let agreed_label = album_with_guid(
            "a3",
            Some(AlbumNamesAs::Publisher),
            Some(RoleAgreement::Both),
            Some("label"),
        );
        let vm = PublisherPageVm::new(facts(vec![agreed_label]));
        assert_eq!(vm.header_badge().role, HeaderRole::Label);
        assert_eq!(vm.header_glow().entity, GlowEntity::Label);
    }
}

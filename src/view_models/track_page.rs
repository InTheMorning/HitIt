//! The track page of the Library and of the Index (ADR 0084 Decision 4,
//! packet 023).
//!
//! Both origins build the track page through this one view model. The
//! origin selects the data source and the commands, not the page. A section
//! shows when its data exists. This module holds no renderer type.
//! `src/ui/shells/track_page.rs` renders the result.

#![warn(clippy::pedantic)]

use crate::api::Feed;
use crate::db;
use crate::metadata::{
    drop_placeholder_source_text, feed_nostr, feed_publication_pubdate, feed_website, TrackContext,
};
use crate::view_models::detail_selection::index_track_guid;
use crate::view_models::download_progress::FeedKey;
use crate::view_models::header_glow::{GlowEntity, HeaderGlowVm};
use crate::view_models::library::{
    description_line_count, BusyItems, DescriptionDisclosureDisplay, DescriptionState,
    LibraryTrackActionVm, LibraryViewModel, TrackRowWork,
};
use crate::view_models::named_feeds::NamedFeed;
use crate::view_models::track_detail::{
    LibraryTrackActionState, TrackDetailPageVm, TrackDetailSurfaceContext, TrackDetailVm,
    TrackNameLinkTarget, TrackPageAction, TrackPageActionDisplay,
};
use crate::view_models::workspace::{IndexTrackTarget, TrackKey};
use crate::view_models::{
    playlist_option_displays, ActionStatusMessageDisplay, PlaylistOptionDisplayVm,
};
use crate::views::{FeedView, IdentityLinkFact, TrackView};

/// The label of the action row of a track page, for each origin
/// (decision 7).
const TRACK_PAGE_ACTIONS_A11Y_LABEL: &str = "Track actions";
/// The accessibility label of the "⋯" menu of a track page.
const TRACK_PAGE_MENU_A11Y_LABEL: &str = "More actions for this track";
/// The accessibility label of the description panel of a track page.
const TRACK_DESCRIPTION_A11Y_LABEL: &str = "Toggle track description";
/// The element id of the description panel of a Library track page.
const LIBRARY_DESCRIPTION_ID: &str = "library-track-description";
/// The element id of the container of an Index track page.
const INDEX_CONTAINER_ID: &str = "index-detail-track";

/// The facts of the feed of a track page, from each origin (ADR 0075
/// Decision B and packet 050). The feed identity section, the "Feed
/// publication date" row and "Copy feed URL" read only these facts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TrackFeedFacts {
    pub(crate) artist_credit: Option<String>,
    /// The feed GUID. `None` when the feed states none.
    pub(crate) feed_guid: Option<String>,
    /// The feed title, trimmed. `None` when the feed has no real title.
    pub(crate) title: Option<String>,
    /// The feed URL, trimmed. `None` when the feed states none.
    pub(crate) feed_url: Option<String>,
    /// The website of the feed.
    pub(crate) website: Option<String>,
    /// The Nostr key of the feed.
    pub(crate) nostr_npub: Option<String>,
    /// The funding links of the feed (ADR 0117 Decision 2).
    pub(crate) funding: Vec<crate::views::FundingLink>,
    /// The publication date of the feed, already formatted, with its
    /// provider: `"RSS"` or `"MusicIndex"`.
    pub(crate) publication_date: Option<(String, &'static str)>,
}

impl TrackFeedFacts {
    /// The facts of a Library feed record.
    #[must_use]
    pub(crate) fn from_api_feed(feed: &Feed) -> Self {
        Self {
            artist_credit: source_text(feed.release_artist.as_deref()),
            feed_guid: feed.feed_guid.clone(),
            title: source_text(feed.title.as_deref()),
            feed_url: source_text(feed.feed_url.as_deref()),
            website: feed_website(feed),
            nostr_npub: feed_nostr(feed),
            funding: crate::views::funding_links_from_facts(
                &feed
                    .source_links
                    .clone()
                    .unwrap_or_default()
                    .into_iter()
                    .map(crate::views::IdentityLinkFact::from)
                    .collect::<Vec<_>>(),
            ),
            publication_date: feed_publication_pubdate(feed),
        }
    }

    /// The facts of an Index feed. `FeedView::from_api` already keeps the
    /// website and the Nostr key in `identity`, and the publication date
    /// in `published` and `published_source`.
    #[must_use]
    pub(crate) fn from_feed_view(feed: &FeedView) -> Self {
        Self {
            artist_credit: feed.artist.clone(),
            feed_guid: feed.feed_guid.clone(),
            title: feed.title.clone(),
            feed_url: feed.feed_url.clone(),
            website: website_from_identity_links(&feed.identity.source_links),
            nostr_npub: feed.identity.nostr_npub.clone(),
            funding: feed.identity.funding.clone(),
            publication_date: feed.published.clone().zip(feed.published_source),
        }
    }
}

/// A trimmed source text, with no placeholder text. `FeedView::from_api`
/// uses the same rule for the title and the feed URL.
fn source_text(value: Option<&str>) -> Option<String> {
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    drop_placeholder_source_text(value.map(str::to_owned))
}

/// The website of a feed from its identity links. This is the rule of
/// `metadata::feed_website`: the first link of type "website" or
/// "`web_page`".
fn website_from_identity_links(links: &[IdentityLinkFact]) -> Option<String> {
    links.iter().find_map(|link| {
        let link_type = link.link_type.as_deref()?;
        if link_type == "website" || link_type == "web_page" {
            link.url.clone()
        } else {
            None
        }
    })
}

/// The Library facts of a track page. The host copies them from its own
/// state. The view model names no Library state type.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LibraryTrackPageState {
    /// The Library track id.
    pub(crate) track_id: i64,
    /// The Library feed id of the album of the track.
    pub(crate) album_feed_id: i64,
    /// The title that the Library gives the page.
    pub(crate) title: String,
    /// The Library state that selects the page actions.
    pub(crate) action_state: LibraryTrackActionState,
    /// The download or removal message of the track. `None` when the
    /// track has no message.
    pub(crate) subscription_message: Option<String>,
    /// Why a `MusicBrainz` lookup cannot start. `None` when it can.
    pub(crate) musicbrainz_reason: Option<&'static str>,
    /// The element id of the page container.
    pub(crate) container_id: &'static str,
}

/// The origin of a track page, with the facts that select its commands.
#[derive(Clone, Debug, Eq, PartialEq)]
enum TrackPageOrigin {
    /// A Library track.
    Library(LibraryTrackPageState),
    /// An Index track that the Library does not hold, with the work of its
    /// download job (ADR 0084 task 030, decision D9).
    Index(TrackRowWork),
}

/// The origin-neutral input of a track page.
#[derive(Clone, Debug)]
pub(crate) struct TrackPageFacts {
    track: TrackView,
    origin: TrackPageOrigin,
    named_feeds: Vec<NamedFeed>,
    feed: Option<TrackFeedFacts>,
    /// The disclosure state of the description. `None` gives the state
    /// that the length of the text selects.
    description_state: Option<DescriptionState>,
    playlists: Vec<PlaylistOptionDisplayVm>,
    /// The state of "Copy Feed URL" of an Index track. `None` when no copy
    /// result shows.
    index_copy: Option<IndexFeedCopy>,
}

/// The state of "Copy Feed URL" of an Index track. The copy reads the album
/// feed first, so the result comes when the read ends (orchestrator choice
/// of ADR 0101 task 008, musicindex ADR 0026 R-NOTICE-1 item 1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum IndexFeedCopy {
    /// The feed read runs.
    Running,
    /// The app copied the feed URL.
    Copied,
    /// `MusicIndex` gave no feed URL for the album.
    NoFeedUrl,
    /// The feed read failed, with the words of the error.
    ReadFailed(String),
}

/// The result that the "⋯" button shows in place of its label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TrackPageMenuResult {
    /// The words on the button.
    pub(crate) label: String,
    /// `true` while the action runs. The button shows the spinner and
    /// takes no input (ADR 0101 task 007).
    pub(crate) busy: bool,
    /// The full words of a failure. `None` when the label says all.
    pub(crate) detail: Option<String>,
}

/// The busy label of "Copy Feed URL" while the feed read runs.
pub(crate) const COPYING_LABEL: &str = "Copying…";

impl IndexFeedCopy {
    /// The result on the "⋯" button.
    #[must_use]
    pub(crate) fn menu_result(&self) -> TrackPageMenuResult {
        let (label, busy, detail) = match self {
            Self::Running => (COPYING_LABEL, true, None),
            Self::Copied => (crate::view_models::album_page::COPIED_LABEL, false, None),
            Self::NoFeedUrl => (
                "No feed URL",
                false,
                Some("Music Index gave no feed URL for the album of this track.".to_string()),
            ),
            Self::ReadFailed(error) => (
                "Copy failed",
                false,
                Some(format!(
                    "App could not read the album of this track from Music Index: {error}"
                )),
            ),
        };
        TrackPageMenuResult {
            label: label.to_string(),
            busy,
            detail,
        }
    }
}

impl TrackPageFacts {
    /// The facts of a Library track. The query layer already read the
    /// track and its feed. This function sends no request.
    #[must_use]
    pub(crate) fn from_library_track(context: &TrackContext, state: LibraryTrackPageState) -> Self {
        Self {
            track: TrackView::from_api(context.track.clone()),
            origin: TrackPageOrigin::Library(state),
            named_feeds: Vec::new(),
            feed: context.feed.as_ref().map(TrackFeedFacts::from_api_feed),
            description_state: None,
            playlists: Vec::new(),
            index_copy: None,
        }
    }

    /// The facts of an Index track. `feed` is the `MusicIndex` feed of the
    /// track. It is `None` while the feed read runs, or after it fails.
    #[must_use]
    pub(crate) fn from_index_track(track: TrackView, feed: Option<&FeedView>) -> Self {
        let named_feeds = feed
            .filter(|feed| !feed.named_feeds.is_empty())
            .map_or_else(
                || track.named_feeds.clone(),
                |feed| feed.named_feeds.clone(),
            );
        Self {
            track,
            origin: TrackPageOrigin::Index(TrackRowWork::Idle),
            named_feeds,
            feed: feed.map(TrackFeedFacts::from_feed_view),
            description_state: None,
            playlists: Vec::new(),
            index_copy: None,
        }
    }

    /// Sets the state of "Copy Feed URL" of an Index track. A Library
    /// track does not change.
    #[must_use]
    pub(crate) fn with_index_copy(mut self, copy: Option<IndexFeedCopy>) -> Self {
        if matches!(self.origin, TrackPageOrigin::Index(_)) {
            self.index_copy = copy;
        }
        self
    }

    /// Sets the queue phase of an Index track (ADR 0084 task 030,
    /// decisions D8 and D9). The page reads the phase of a job of its own
    /// track, then the phase of a release job of its feed. A Library track
    /// does not change.
    #[must_use]
    pub(crate) fn with_index_track_work(mut self, busy: &BusyItems) -> Self {
        if !matches!(self.origin, TrackPageOrigin::Index(_)) {
            return self;
        }
        let key = FeedKey::new(self.track.feed_guid.as_deref(), None, None);
        // A track with no GUID has no track job, so only a release job of
        // its feed changes the page.
        let guid = index_track_guid(&self.track).unwrap_or_default();
        let work = key.map_or(TrackRowWork::Idle, |key| {
            busy.index_track_work(&key, guid.trim())
        });
        self.origin = TrackPageOrigin::Index(work);
        self
    }

    /// Sets the named feeds of the album feed of the track (ADR 0085
    /// Decisions 5 and 6).
    #[must_use]
    pub(crate) fn with_named_feeds(mut self, named_feeds: Vec<NamedFeed>) -> Self {
        self.named_feeds = named_feeds;
        self
    }

    /// Sets the disclosure state of the description. Each host keeps its
    /// own state store.
    #[must_use]
    pub(crate) fn with_description_state(mut self, state: DescriptionState) -> Self {
        self.description_state = Some(state);
        self
    }

    /// Sets the playlists of the "Add to playlist" popover.
    #[must_use]
    pub(crate) fn with_playlists(mut self, playlists: &[db::Playlist]) -> Self {
        self.playlists = playlist_option_displays(playlists);
        self
    }
}

/// The key of the description state of an Index track. It is the Index
/// activation target of the track, built the same way as the click key of
/// a track row.
#[must_use]
pub(crate) fn index_track_description_key(track: &TrackView) -> IndexTrackTarget {
    TrackKey::from_index_track_target(
        track.feed_guid.as_deref(),
        index_track_guid(track).unwrap_or_default(),
    )
    .index_target()
}

/// One command of a track page. The host runs it on the data that it holds
/// at the time of the click.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TrackPageCommand {
    /// Run a page action.
    Action(TrackPageAction),
    /// Add the track to the playlist with this id.
    AddToPlaylist(i64),
    /// Make a playlist with this name, and add the track to it.
    CreatePlaylist(String),
    /// Open or close the description.
    ToggleDescription,
    /// Open the page of a name link.
    OpenNameLink(TrackNameLinkTarget),
    /// The "⋯" menu opened. The host clears the result on the button.
    MenuOpened,
}

/// One display-ready action of a track page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TrackPageActionVm {
    pub(crate) action: TrackPageAction,
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) a11y_label: String,
    pub(crate) available: bool,
    pub(crate) destructive: bool,
    /// The text under an unavailable menu item that tells why. `None`
    /// when the item has no such text.
    pub(crate) reason: Option<&'static str>,
    /// The result that the "⋯" button shows after the action. `None` when
    /// the result is not known at once: the copy of an Index track reads
    /// its feed first, and the row gives its result in `menu_result`.
    pub(crate) result_label: Option<&'static str>,
}

/// The action row of a track page (ADR 0101 Decision 5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TrackPageActionRowVm {
    /// The filled button. It is `None` until a track page has an audio
    /// action.
    pub(crate) filled: Option<TrackPageActionVm>,
    /// The plain buttons. Download is first.
    pub(crate) plain: Vec<TrackPageActionVm>,
    /// The items of the "⋯" menu. A destructive item is last.
    pub(crate) menu: Vec<TrackPageActionVm>,
    /// The element id of the "⋯" menu.
    pub(crate) menu_id: String,
    /// The accessibility label of the "⋯" menu.
    pub(crate) menu_a11y_label: &'static str,
    /// The result on the "⋯" button that the host holds. `None` when the
    /// button shows its icon, or the result of a copy that ended at once.
    pub(crate) menu_result: Option<TrackPageMenuResult>,
    /// The accessibility label of the action row.
    pub(crate) a11y_label: &'static str,
    /// The status message below the row. `None` when no message exists.
    pub(crate) message: Option<ActionStatusMessageDisplay>,
    /// The element id of the playlist popover. `None` when the track
    /// cannot go into a playlist.
    pub(crate) playlist_popover_id: Option<String>,
    /// The playlists of the popover.
    pub(crate) playlists: Vec<PlaylistOptionDisplayVm>,
}

/// The description panel of a track page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TrackPageDescriptionVm {
    /// The element id of the panel.
    pub(crate) id: String,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: &'static str,
    pub(crate) display: DescriptionDisclosureDisplay,
}

/// The track page: the shared surface and the parts that differ by origin.
#[derive(Debug)]
pub(crate) struct TrackPageVm<'a> {
    pub(crate) page: TrackDetailPageVm<'a>,
    pub(crate) actions: TrackPageActionRowVm,
    pub(crate) description: Option<TrackPageDescriptionVm>,
    /// The page has the "Inspect Sources" menu item (ADR 0089 Decision 8).
    /// Only a page with Library inspection facts has it.
    pub(crate) inspect_sources: bool,
    /// The element id of the page container.
    pub(crate) container_id: &'static str,
    /// The glow behind the header (ADR 0101 Decision 4, musicindex ADR 0021
    /// R-ART-5). The image of the track is the one candidate, and the album
    /// cover comes next when the track has none.
    pub(crate) header_glow: HeaderGlowVm,
}

/// Builds the track page of `facts`.
#[must_use]
pub(crate) fn track_page_vm(facts: &TrackPageFacts) -> TrackPageVm<'_> {
    let context = match &facts.origin {
        TrackPageOrigin::Library(_) => TrackDetailSurfaceContext::Library,
        TrackPageOrigin::Index(_) => TrackDetailSurfaceContext::Discover,
    };
    let mut detail = TrackDetailVm::new(&facts.track, context)
        .with_named_feeds(&facts.named_feeds)
        .with_feed_identity(facts.feed.as_ref());
    if let TrackPageOrigin::Library(state) = &facts.origin {
        detail = detail
            .with_override_title(Some(&state.title))
            .with_album_feed_id(state.album_feed_id)
            .with_library_state(state.action_state);
    }
    if let TrackPageOrigin::Index(work) = facts.origin {
        detail = detail.with_index_download_busy(work.queue_word().is_some());
    }
    let mut actions = track_page_action_row(facts, &detail);
    let description = track_page_description(facts, &detail);
    let (inspect_sources, container_id) = match &facts.origin {
        TrackPageOrigin::Library(state) => (true, state.container_id),
        TrackPageOrigin::Index(_) => (false, INDEX_CONTAINER_ID),
    };
    if inspect_sources {
        // The item goes before "MusicBrainz lookup" or the destructive item.
        let item = track_page_action_vm(
            TrackPageActionDisplay::new(TrackPageAction::InspectSources, true),
            "track-page-menu",
            None,
        );
        let position = actions
            .menu
            .iter()
            .position(|menu| {
                matches!(
                    menu.action,
                    TrackPageAction::MusicBrainzLookup | TrackPageAction::RemoveTrack
                )
            })
            .unwrap_or(actions.menu.len());
        actions.menu.insert(position, item);
    }
    TrackPageVm {
        page: detail.page(),
        actions,
        description,
        inspect_sources,
        container_id,
        header_glow: HeaderGlowVm::resolve(
            GlowEntity::Track,
            facts.track.display_artwork_url(),
            [
                facts.track.track_image_url.as_deref(),
                facts.track.feed_image_url.as_deref(),
                facts.track.image_url.as_deref(),
            ]
            .into_iter()
            .flatten(),
        ),
    }
}

/// The glow behind the header of a Library track page: the image of the
/// track, or else the cover of its album. The cover of the album is also
/// the fallback of an image that does not read.
#[must_use]
pub(crate) fn library_track_header_glow(track: &crate::db::TrackRow) -> HeaderGlowVm {
    let own = track
        .track_image_href
        .as_deref()
        .or(track.album_image_href.as_deref());
    HeaderGlowVm::resolve(GlowEntity::Track, own, track.album_image_href.as_deref())
}

/// The action row of a track page. Each element id stays the id of its
/// origin (decision 16).
fn track_page_action_row(
    facts: &TrackPageFacts,
    detail: &TrackDetailVm<'_>,
) -> TrackPageActionRowVm {
    let actions = detail.page_actions();
    match &facts.origin {
        TrackPageOrigin::Library(state) => {
            let action_vm = |display: TrackPageActionDisplay, place: &str| {
                let reason = (display.action == TrackPageAction::MusicBrainzLookup
                    && !display.available)
                    .then_some(state.musicbrainz_reason)
                    .flatten();
                track_page_action_vm(display, &format!("track-page-{place}"), reason)
            };
            let message = LibraryTrackActionVm::new(state.subscription_message.as_deref())
                .subscription_message_display();
            TrackPageActionRowVm {
                filled: actions.filled.map(|display| action_vm(display, "action")),
                plain: actions
                    .plain
                    .iter()
                    .map(|display| action_vm(*display, "action"))
                    .collect(),
                menu: actions
                    .menu
                    .iter()
                    .map(|display| action_vm(*display, "menu"))
                    .collect(),
                menu_id: format!("track-page-menu-{}", state.track_id),
                menu_a11y_label: TRACK_PAGE_MENU_A11Y_LABEL,
                menu_result: None,
                a11y_label: TRACK_PAGE_ACTIONS_A11Y_LABEL,
                message,
                playlist_popover_id: Some(
                    LibraryTrackActionVm::playlist_display(state.track_id).popover_id,
                ),
                playlists: facts.playlists.clone(),
            }
        }
        TrackPageOrigin::Index(work) => {
            let feed_guid = facts
                .track
                .feed_guid
                .as_deref()
                .map(str::trim)
                .filter(|feed_guid| !feed_guid.is_empty());
            let action_vm = |display: TrackPageActionDisplay, place: &str| TrackPageActionVm {
                result_label: None,
                ..track_page_action_vm(display, &format!("index-track-page-{place}"), None)
            };
            // An Index track with no feed GUID has no menu: each menu
            // command reads the album feed by its GUID.
            let menu = match feed_guid {
                Some(_) => actions
                    .menu
                    .iter()
                    .map(|display| action_vm(*display, "menu"))
                    .collect(),
                None => Vec::new(),
            };
            TrackPageActionRowVm {
                filled: actions.filled.map(|display| action_vm(display, "action")),
                plain: actions
                    .plain
                    .iter()
                    .map(|display| action_vm(*display, "action"))
                    .collect(),
                menu,
                menu_id: format!("index-track-page-menu-{}", feed_guid.unwrap_or("unknown")),
                menu_a11y_label: TRACK_PAGE_MENU_A11Y_LABEL,
                menu_result: facts.index_copy.as_ref().map(IndexFeedCopy::menu_result),
                a11y_label: TRACK_PAGE_ACTIONS_A11Y_LABEL,
                // The message slot of the Library track page shows the
                // queue word (ADR 0084 task 030, decision D8).
                message: work
                    .queue_word()
                    .and_then(|word| ActionStatusMessageDisplay::subscription(Some(word))),
                playlist_popover_id: None,
                playlists: Vec::new(),
            }
        }
    }
}

/// One action. The page knows no release kind, so the label says
/// "Download release" (ADR 0084 Decision 5).
fn track_page_action_vm(
    display: TrackPageActionDisplay,
    id_prefix: &str,
    reason: Option<&'static str>,
) -> TrackPageActionVm {
    let action = display.action;
    TrackPageActionVm {
        action,
        id: format!("{id_prefix}:{action:?}"),
        label: action.label(None),
        a11y_label: action.a11y_label(None),
        available: display.available,
        destructive: action.is_destructive(),
        reason,
        result_label: action.result_label(),
    }
}

/// The description panel of a track page: one text rule and one
/// projection for each origin (decision 10). `None` when the track has no
/// description.
fn track_page_description(
    facts: &TrackPageFacts,
    detail: &TrackDetailVm<'_>,
) -> Option<TrackPageDescriptionVm> {
    let description = detail.description();
    let text = LibraryViewModel::display_description_text(description.as_deref())?;
    let state = facts
        .description_state
        .unwrap_or_else(|| DescriptionState::project(description_line_count(Some(text))));
    let id = match &facts.origin {
        TrackPageOrigin::Library(_) => LIBRARY_DESCRIPTION_ID.to_owned(),
        TrackPageOrigin::Index(_) => format!(
            "index-track-description:{}",
            index_track_description_key(&facts.track)
        ),
    };
    Some(TrackPageDescriptionVm {
        id,
        label: detail.labels().description_label(),
        a11y_label: TRACK_DESCRIPTION_A11Y_LABEL,
        display: DescriptionDisclosureDisplay::project(text, state),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{SourceEntityId, SourceEntityLink};

    /// One recorded feed with a website, a Nostr key, a channel `pubDate`
    /// and a feed URL.
    fn recorded_feed() -> Feed {
        Feed {
            feed_guid: Some("feed-guid".into()),
            title: Some("MoeFactz".into()),
            feed_url: Some("https://example.test/feed.xml".into()),
            channel_pub_date: Some(1_758_369_600),
            source_links: Some(vec![SourceEntityLink {
                link_type: Some("website".into()),
                url: Some("https://example.test/feed".into()),
                ..Default::default()
            }]),
            source_ids: Some(vec![SourceEntityId {
                scheme: Some("nostr_npub".into()),
                value: Some("npub1feed".into()),
                ..Default::default()
            }]),
            ..Default::default()
        }
    }

    /// R23-01: the Library feed and the Index feed give equal facts for
    /// one feed.
    #[test]
    fn adr_0084_track_page_r23_01_both_feed_sources_give_equal_facts() {
        let feed = recorded_feed();
        let library = TrackFeedFacts::from_api_feed(&feed);
        let index = TrackFeedFacts::from_feed_view(&FeedView::from_api(feed));

        assert_eq!(library, index);
        assert_eq!(
            library.website.as_deref(),
            Some("https://example.test/feed")
        );
        assert_eq!(library.nostr_npub.as_deref(), Some("npub1feed"));
        assert_eq!(
            library.publication_date,
            Some(("Sep 20, 2025".to_string(), "RSS"))
        );
        assert_eq!(
            library.feed_url.as_deref(),
            Some("https://example.test/feed.xml")
        );
    }

    /// R23-01: a "`web_page`" link gives the same website from each source.
    #[test]
    fn adr_0084_track_page_r23_01_web_page_link_gives_equal_website() {
        let mut feed = recorded_feed();
        feed.source_links = Some(vec![SourceEntityLink {
            link_type: Some("web_page".into()),
            url: Some("https://example.test/page".into()),
            ..Default::default()
        }]);
        let library = TrackFeedFacts::from_api_feed(&feed);
        let index = TrackFeedFacts::from_feed_view(&FeedView::from_api(feed));

        assert_eq!(library, index);
        assert_eq!(
            library.website.as_deref(),
            Some("https://example.test/page")
        );
    }

    use crate::api::Track;
    use crate::metadata::TrackContext;
    use crate::view_models::track_detail::TrackDetailSummaryRow;

    const TRACK_ID: i64 = 42;
    const ALBUM_FEED_ID: i64 = 7;

    /// One recorded track of the recorded feed, with no date of its own.
    fn recorded_track() -> Track {
        Track {
            track_guid: Some("track-guid".into()),
            feed_guid: Some("feed-guid".into()),
            feed_title: Some("MoeFactz".into()),
            title: Some("Song".into()),
            duration_secs: Some(125),
            track_number: Some(3),
            description: Some("A track description".into()),
            ..Default::default()
        }
    }

    fn library_state(action_state: LibraryTrackActionState) -> LibraryTrackPageState {
        LibraryTrackPageState {
            track_id: TRACK_ID,
            album_feed_id: ALBUM_FEED_ID,
            title: "Song".into(),
            action_state,
            subscription_message: None,
            musicbrainz_reason: Some("Download the track first"),
            container_id: "track-detail-scroll",
        }
    }

    fn library_facts(feed: Option<Feed>) -> TrackPageFacts {
        let context = TrackContext::new(recorded_track(), feed);
        TrackPageFacts::from_library_track(
            &context,
            library_state(LibraryTrackActionState::default()),
        )
    }

    fn index_facts(feed: Option<&Feed>) -> TrackPageFacts {
        let feed = feed.cloned().map(FeedView::from_api);
        TrackPageFacts::from_index_track(TrackView::from_api(recorded_track()), feed.as_ref())
    }

    fn summary_labels(rows: &[TrackDetailSummaryRow]) -> Vec<&str> {
        rows.iter().map(|row| row.label.as_str()).collect()
    }

    /// R23-02: the defect fix. An Index track page with feed facts gives
    /// the feed identity section. It names the feed title and holds the
    /// feed website and the feed Nostr key.
    #[test]
    fn adr_0084_track_page_r23_02_index_track_shows_the_feed_identity_section() {
        let feed = recorded_feed();
        let facts = index_facts(Some(&feed));
        let vm = track_page_vm(&facts);

        let section = vm
            .page
            .feed_identity_section()
            .expect("an Index track with feed facts has a feed identity section");
        assert_eq!(section.owner_label, "MoeFactz");
        assert_eq!(
            section
                .actions
                .iter()
                .map(|action| action.payload.clone())
                .collect::<Vec<_>>(),
            vec![
                Some("https://example.test/feed".to_string()),
                Some("npub1feed".to_string()),
            ]
        );
    }

    /// R23-03: the defect fix. An Index track with no date of its own shows
    /// "Feed publication date". A track with its own date has no such row.
    #[test]
    fn adr_0084_track_page_r23_03_index_track_shows_the_feed_publication_date() {
        let feed = recorded_feed();
        let facts = index_facts(Some(&feed));
        let vm = track_page_vm(&facts);
        let rows = vm.page.detail().summary_rows();
        assert!(rows
            .iter()
            .any(|row| row.label == "Feed publication date" && row.value == "Sep 20, 2025 (RSS)"));

        let mut dated = recorded_track();
        dated.pub_date = Some(1_712_275_200);
        let feed_view = FeedView::from_api(feed);
        let facts = TrackPageFacts::from_index_track(TrackView::from_api(dated), Some(&feed_view));
        let vm = track_page_vm(&facts);
        assert!(
            !summary_labels(&vm.page.detail().summary_rows()).contains(&"Feed publication date")
        );
    }

    /// R23-04: an Index track with no feed facts, while the read runs or
    /// after it fails, gives no feed section and no "Feed publication
    /// date" row. The other sections stay the same.
    #[test]
    fn adr_0084_track_page_r23_04_index_track_without_feed_facts_keeps_its_page() {
        let feed = recorded_feed();
        let with_facts = index_facts(Some(&feed));
        let without_facts = index_facts(None);
        let with_vm = track_page_vm(&with_facts);
        let without_vm = track_page_vm(&without_facts);

        assert!(without_vm.page.feed_identity_section().is_none());
        let without_rows = without_vm.page.detail().summary_rows();
        assert!(!summary_labels(&without_rows).contains(&"Feed publication date"));
        let with_rows: Vec<_> = with_vm
            .page
            .detail()
            .summary_rows()
            .into_iter()
            .filter(|row| row.label != "Feed publication date")
            .collect();
        assert_eq!(with_rows, without_rows);
        assert_eq!(
            with_vm.page.detail().display_title(),
            without_vm.page.detail().display_title()
        );
        assert_eq!(
            with_vm.page.detail().name_links(),
            without_vm.page.detail().name_links()
        );
        assert_eq!(
            with_vm.page.identity_actions(),
            without_vm.page.identity_actions()
        );
        assert_eq!(
            with_vm.page.detail().credits(),
            without_vm.page.detail().credits()
        );
        assert_eq!(with_vm.description, without_vm.description);
        assert_eq!(
            with_vm.actions.plain[0].action,
            without_vm.actions.plain[0].action
        );
    }

    /// R23-06: a Library track and the same track as an Index track, with
    /// the same feed, give an equal page. Only the actions, the ids, the
    /// link targets and `inspect_sources` differ.
    #[test]
    fn adr_0084_track_page_r23_06_both_origins_give_an_equal_page() {
        let feed = recorded_feed();
        let library = library_facts(Some(feed.clone()));
        let index = index_facts(Some(&feed));
        let library_vm = track_page_vm(&library);
        let index_vm = track_page_vm(&index);
        let (library_page, index_page) = (library_vm.page.detail(), index_vm.page.detail());

        assert_eq!(library_page.display_title(), index_page.display_title());
        assert_eq!(library_page.display_artist(), index_page.display_artist());
        let labels = |links: Vec<crate::view_models::track_detail::TrackNameLinkVm>| {
            links
                .into_iter()
                .map(|link| (link.label, link.a11y_label, link.note))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(library_page.name_links()),
            labels(index_page.name_links())
        );
        assert_eq!(
            library_vm.page.identity_actions(),
            index_vm.page.identity_actions()
        );
        assert_eq!(library_page.summary_rows(), index_page.summary_rows());
        assert_eq!(library_page.credits(), index_page.credits());
        let library_section = library_vm.page.feed_identity_section();
        assert!(library_section.is_some());
        assert_eq!(library_section, index_vm.page.feed_identity_section());
        let library_description = library_vm.description.expect("a description");
        let index_description = index_vm.description.expect("a description");
        assert_eq!(library_description.display, index_description.display);
        assert_eq!(library_description.label, index_description.label);

        assert_ne!(library_description.id, index_description.id);
        assert!(library_vm.inspect_sources);
        assert!(!index_vm.inspect_sources);
        assert_ne!(library_vm.actions, index_vm.actions);
    }

    /// R23-09: `inspect_sources` is true for Library facts and false for
    /// Index facts. Only the Library page has the "Inspect Sources" item.
    #[test]
    fn adr_0084_track_page_r23_09_only_library_facts_inspect_sources() {
        let library_facts = library_facts(None);
        let index_facts = index_facts(None);
        let library = track_page_vm(&library_facts);
        let index = track_page_vm(&index_facts);
        assert!(library.inspect_sources);
        assert!(!index.inspect_sources);
        assert!(library
            .actions
            .menu
            .iter()
            .any(|item| item.action == TrackPageAction::InspectSources));
        assert!(!index
            .actions
            .menu
            .iter()
            .any(|item| item.action == TrackPageAction::InspectSources));
    }

    /// R23-07: for each Library state, the Library action row gives the
    /// filled action, the plain actions, the menu, each element id and the
    /// status message of the Library track page before packet 023.
    #[test]
    fn adr_0084_track_page_r23_07_library_action_row_keeps_each_state() {
        let feed = recorded_feed();
        let feed_facts = TrackFeedFacts::from_api_feed(&feed);
        let track_view = TrackView::from_api(recorded_track());
        for bits in 0_u8..16 {
            let action_state = LibraryTrackActionState {
                downloaded: bits & 1 != 0,
                subscription_busy: bits & 2 != 0,
                musicbrainz_available: bits & 4 != 0,
                release_download_active: bits & 8 != 0,
            };
            let mut state = library_state(action_state);
            state.subscription_message = action_state
                .subscription_busy
                .then(|| "Downloading...".to_string());
            let context = TrackContext::new(recorded_track(), Some(feed.clone()));
            let facts = TrackPageFacts::from_library_track(&context, state.clone());
            let row = track_page_vm(&facts).actions;

            let expected = TrackDetailVm::new(&track_view, TrackDetailSurfaceContext::Library)
                .with_feed_identity(Some(&feed_facts))
                .with_library_state(action_state)
                .page_actions();
            let ids = |displays: &[TrackPageActionDisplay], place: &str| {
                displays
                    .iter()
                    .map(|display| {
                        (
                            display.action,
                            display.available,
                            format!("track-page-{place}:{:?}", display.action),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            let actual = |actions: &[TrackPageActionVm]| {
                actions
                    .iter()
                    .map(|action| (action.action, action.available, action.id.clone()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(row.filled, None, "filled action of {action_state:?}");
            assert_eq!(expected.filled, None);
            assert_eq!(actual(&row.plain), ids(&expected.plain, "action"));
            // ADR 0089 Decision 8: the page adds "Inspect Sources" to the menu.
            let shared_menu: Vec<_> = row
                .menu
                .iter()
                .filter(|item| item.action != TrackPageAction::InspectSources)
                .cloned()
                .collect();
            assert_eq!(actual(&shared_menu), ids(&expected.menu, "menu"));
            assert_eq!(row.menu_id, format!("track-page-menu-{TRACK_ID}"));
            assert_eq!(row.a11y_label, "Track actions");
            assert_eq!(row.menu_a11y_label, "More actions for this track");
            assert_eq!(
                row.playlist_popover_id.as_deref(),
                Some(format!("track-inspector-add:{TRACK_ID}").as_str())
            );
            assert_eq!(
                row.message,
                LibraryTrackActionVm::new(state.subscription_message.as_deref())
                    .subscription_message_display()
            );
            assert_eq!(row.message.is_some(), action_state.subscription_busy);
            for item in &row.menu {
                let has_reason =
                    item.action == TrackPageAction::MusicBrainzLookup && !item.available;
                assert_eq!(item.reason.is_some(), has_reason);
            }
        }
    }

    /// R23-08: the Index action row gives the plain "Download Release", no
    /// filled action, no message and the ids of the Index track page. With
    /// no feed GUID, the button is unavailable and the menu is
    /// empty.
    #[test]
    fn adr_0084_track_page_r23_08_index_action_row_keeps_its_ids() {
        let facts = index_facts(None);
        let row = track_page_vm(&facts).actions;
        assert_eq!(row.plain[0].action, TrackPageAction::DownloadAlbum);
        assert!(row.plain[0].available);
        assert_eq!(row.plain[0].id, "index-track-page-action:DownloadAlbum");
        assert_eq!(row.plain[0].label, "Download Release");
        assert_eq!(row.plain.len(), 1);
        assert_eq!(row.filled, None);
        assert!(row.message.is_none());
        assert!(row.playlist_popover_id.is_none());
        assert_eq!(row.menu_id, "index-track-page-menu-feed-guid");
        assert_eq!(
            row.menu
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["index-track-page-menu:CopyFeedUrl"]
        );
        assert_eq!(row.a11y_label, "Track actions");

        let mut no_guid = recorded_track();
        no_guid.feed_guid = None;
        let feed = recorded_feed();
        let feed_view = FeedView::from_api(feed);
        let facts =
            TrackPageFacts::from_index_track(TrackView::from_api(no_guid), Some(&feed_view));
        let row = track_page_vm(&facts).actions;
        assert_eq!(row.plain[0].action, TrackPageAction::DownloadAlbum);
        assert!(!row.plain[0].available);
        assert!(row.menu.is_empty());
    }

    /// ADR 0101 task 008, orchestrator choice: the "⋯" button of an Index
    /// track page is busy while the feed read of "Copy Feed URL" runs. Then
    /// it shows "Copied", or the failure words. A Library track has no such
    /// result.
    #[test]
    fn adr_0101_task_008_index_copy_shows_its_result_on_the_menu_button() {
        let result = |copy: Option<IndexFeedCopy>| {
            track_page_vm(&index_facts(None).with_index_copy(copy))
                .actions
                .menu_result
        };
        assert_eq!(result(None), None);
        let running = result(Some(IndexFeedCopy::Running)).expect("busy result");
        assert_eq!(
            (running.label.as_str(), running.busy),
            (COPYING_LABEL, true)
        );
        let copied = result(Some(IndexFeedCopy::Copied)).expect("copied result");
        assert_eq!((copied.label.as_str(), copied.busy), ("Copied", false));
        assert_eq!(copied.detail, None);
        let failed =
            result(Some(IndexFeedCopy::ReadFailed("timeout".into()))).expect("failed result");
        assert_eq!((failed.label.as_str(), failed.busy), ("Copy failed", false));
        assert!(failed
            .detail
            .is_some_and(|words| words.ends_with(": timeout")));
        let no_url = result(Some(IndexFeedCopy::NoFeedUrl)).expect("no URL result");
        assert_eq!(no_url.label, "No feed URL");
        assert!(no_url.detail.is_some());

        let library = library_facts(None).with_index_copy(Some(IndexFeedCopy::Copied));
        assert_eq!(track_page_vm(&library).actions.menu_result, None);
    }

    /// R23-10: the album name link is a data rule. A Library album feed id
    /// gives `LibraryAlbum`. Else the feed GUID gives `IndexAlbum`. The
    /// context does not select it.
    #[test]
    fn adr_0084_track_page_r23_10_album_link_target_is_a_data_rule() {
        let track = TrackView::from_api(recorded_track());
        for context in [
            TrackDetailSurfaceContext::Library,
            TrackDetailSurfaceContext::Discover,
        ] {
            let with_id = TrackDetailVm::new(&track, context).with_album_feed_id(ALBUM_FEED_ID);
            assert_eq!(
                with_id.name_links()[0].target,
                TrackNameLinkTarget::LibraryAlbum(ALBUM_FEED_ID),
                "{context:?} with a Library album feed id"
            );
            let without_id = TrackDetailVm::new(&track, context);
            assert_eq!(
                without_id.name_links()[0].target,
                TrackNameLinkTarget::IndexAlbum {
                    feed_guid: "feed-guid".to_string()
                },
                "{context:?} with no Library album feed id"
            );
        }
        let library = library_facts(None);
        assert_eq!(
            track_page_vm(&library).page.detail().name_links()[0].target,
            TrackNameLinkTarget::LibraryAlbum(ALBUM_FEED_ID)
        );
        let index = index_facts(None);
        assert_eq!(
            track_page_vm(&index).page.detail().name_links()[0].target,
            TrackNameLinkTarget::IndexAlbum {
                feed_guid: "feed-guid".to_string()
            }
        );
    }

    /// The work of an Index track page with the jobs of `activity`.
    fn index_page_row(
        activity: crate::view_models::download_progress::DownloadActivity,
    ) -> TrackPageActionRowVm {
        let busy = BusyItems::new(activity, std::collections::BTreeSet::new());
        let track = TrackView {
            title: Some("Song A".to_owned()),
            feed_guid: Some("index-feed".to_owned()),
            track_guid: Some("guid-a".to_owned()),
            ..TrackView::default()
        };
        let facts = TrackPageFacts::from_index_track(track, None).with_index_track_work(&busy);
        track_page_vm(&facts).actions
    }

    fn message_text(row: &TrackPageActionRowVm) -> Option<String> {
        row.message.as_ref().map(|message| message.text.clone())
    }

    /// R30-13 (ADR 0084 task 030, decision D8): an Index track page with no
    /// job gives "Download album", available. A queued job makes it not
    /// available, with "Queued". A running job makes it not available, with
    /// "Downloading...".
    #[test]
    fn adr_0084_music_open_defects_r30_13_index_track_page_shows_the_queue_word() {
        use crate::view_models::download_progress::{DownloadActivity, FeedKey};
        use std::collections::BTreeSet;

        let key = FeedKey::Guid("index-feed".to_owned());
        let idle = index_page_row(DownloadActivity::default());
        assert_eq!(idle.plain[0].action, TrackPageAction::DownloadAlbum);
        assert!(idle.plain[0].available);
        assert_eq!(message_text(&idle), None);

        let queued = index_page_row(DownloadActivity {
            keys: BTreeSet::from([key.clone()]),
            release_keys: BTreeSet::from([key.clone()]),
            ..DownloadActivity::default()
        });
        assert_eq!(queued.plain[0].action, TrackPageAction::DownloadAlbum);
        assert!(!queued.plain[0].available);
        assert_eq!(message_text(&queued).as_deref(), Some("Queued"));

        let running = index_page_row(DownloadActivity {
            keys: BTreeSet::from([key.clone()]),
            release_keys: BTreeSet::from([key.clone()]),
            in_flight_keys: BTreeSet::from([key.clone()]),
            in_flight_release_keys: BTreeSet::from([key]),
            ..DownloadActivity::default()
        });
        assert!(!running.plain[0].available);
        assert_eq!(message_text(&running).as_deref(), Some("Downloading..."));
    }

    /// R30-14 (ADR 0084 task 030, decision D9): a job of another track of
    /// the same release does not change the page. A job of the track
    /// itself and a release job of the key do.
    #[test]
    fn adr_0084_music_open_defects_r30_14_only_own_jobs_change_the_page() {
        use crate::view_models::download_progress::{DownloadActivity, FeedKey};
        use std::collections::BTreeSet;

        let key = FeedKey::Guid("index-feed".to_owned());
        let other = index_page_row(DownloadActivity {
            keys: BTreeSet::from([key.clone()]),
            index_tracks: BTreeSet::from([(key.clone(), "guid-b".to_owned())]),
            ..DownloadActivity::default()
        });
        assert!(other.plain[0].available);
        assert_eq!(message_text(&other), None);

        let own = index_page_row(DownloadActivity {
            keys: BTreeSet::from([key.clone()]),
            index_tracks: BTreeSet::from([(key.clone(), "guid-a".to_owned())]),
            ..DownloadActivity::default()
        });
        assert!(!own.plain[0].available);
        assert_eq!(message_text(&own).as_deref(), Some("Queued"));

        let release = index_page_row(DownloadActivity {
            keys: BTreeSet::from([key.clone()]),
            release_keys: BTreeSet::from([key]),
            ..DownloadActivity::default()
        });
        assert!(!release.plain[0].available);
    }

    /// M4 (ADR 0101 Decision 4, task 002): a track page takes its glow from
    /// the image of the track, or else the album cover. With no image, the
    /// glow has the track color.
    #[test]
    fn adr_0101_header_glow_m4_track_page_glow() {
        let track = TrackView {
            image_url: Some("https://example.test/track.jpg".into()),
            ..TrackView::from_api(recorded_track())
        };
        let facts = TrackPageFacts::from_index_track(track, None);
        let glow = track_page_vm(&facts).header_glow;
        assert_eq!(glow.entity, GlowEntity::Track);
        assert_eq!(glow.urls, vec!["https://example.test/track.jpg"]);

        let bare = TrackView {
            image_url: None,
            ..TrackView::from_api(recorded_track())
        };
        let facts = TrackPageFacts::from_index_track(bare, None);
        let glow = track_page_vm(&facts).header_glow;
        assert!(glow.urls.is_empty(), "no image gives the entity color");
    }

    /// M4 (task 002 correction 8): a track with no image of its own takes
    /// the album cover. With an image of its own, the album cover is the
    /// fallback.
    #[test]
    fn adr_0101_header_glow_m4_track_page_uses_the_album_cover() {
        let album_only = TrackView {
            track_image_url: None,
            feed_image_url: Some("https://example.test/album.jpg".into()),
            image_url: None,
            ..TrackView::from_api(recorded_track())
        };
        let glow = track_page_vm(&TrackPageFacts::from_index_track(album_only, None)).header_glow;
        assert_eq!(glow.urls, vec!["https://example.test/album.jpg"]);
        assert!(glow.fallback_urls.is_empty());

        let both = TrackView {
            track_image_url: Some("https://example.test/track.jpg".into()),
            feed_image_url: Some("https://example.test/album.jpg".into()),
            image_url: None,
            ..TrackView::from_api(recorded_track())
        };
        let glow = track_page_vm(&TrackPageFacts::from_index_track(both, None)).header_glow;
        assert_eq!(glow.urls, vec!["https://example.test/track.jpg"]);
        assert_eq!(glow.fallback_urls, vec!["https://example.test/album.jpg"]);
    }

    /// M4 (task 002 correction 8): the glow of a Library track page comes
    /// from the stored track image, or else the stored album cover.
    #[test]
    fn adr_0101_header_glow_m4_library_track_glow() {
        let mut row = crate::db::TrackRow {
            track_image_href: Some(" https://example.test/track.jpg ".into()),
            album_image_href: Some("https://example.test/album.jpg".into()),
            ..crate::db::TrackRow::default()
        };
        let glow = library_track_header_glow(&row);
        assert_eq!(glow.entity, GlowEntity::Track);
        assert_eq!(glow.urls, vec!["https://example.test/track.jpg"]);
        assert_eq!(glow.fallback_urls, vec!["https://example.test/album.jpg"]);

        row.track_image_href = None;
        let glow = library_track_header_glow(&row);
        assert_eq!(glow.urls, vec!["https://example.test/album.jpg"]);
        assert!(glow.fallback_urls.is_empty());

        row.album_image_href = None;
        assert!(library_track_header_glow(&row).urls.is_empty());
    }
}

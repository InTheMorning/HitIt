//! ADR 0097 task 003: fit checks for the item pages.

use super::{draw_and_read, init, top_app, LONG_TITLE, WIDTHS};
use crate::app::{
    name_level_dispatch::NameLevelPageState,
    publisher_dispatch::PublisherPageState,
    search_dispatch::{IndexFeedDetailState, IndexTrackDetailState},
};
use crate::library::fit_fixtures;
use crate::ui::layouts::WINDOW_HEIGHT;
use crate::ui::primitives::fit_probe;
use crate::view_models::artist_identity::ArtistNameKey;
use crate::view_models::name_level_page::{NameLevelIndexRelease, NameLevelIndexState};
use crate::view_models::publisher_page::PublisherPageContext;
use crate::view_models::workspace::{
    FrameNavigationEntry, NavigationPathStart, ReleaseKey, TrackKey, TrackPageSource,
};
use gpui::{size, AppContext, Entity};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, Debug)]
enum PageCase {
    LibraryRelease,
    IndexRelease,
    FailedRelease,
    LibraryTrack,
    IndexTrack,
    FailedTrack,
    LibraryFeed,
    LibraryFeedOtherAlbumsFailed,
    IndexFeed,
    FailedFeed,
    NameLevel,
    FailedNameLevel,
    Playlist,
    SinglesGroup,
    WindowGroup,
}

impl PageCase {
    fn label(self) -> &'static str {
        match self {
            Self::LibraryRelease => "release page, Library",
            Self::IndexRelease => "release page, Index",
            Self::FailedRelease => "release page, failed Index request",
            Self::LibraryTrack => "track page, Library",
            Self::IndexTrack => "track page, Index",
            Self::FailedTrack => "track page, failed Index request",
            Self::LibraryFeed => "feed page, Library context",
            Self::LibraryFeedOtherAlbumsFailed => "feed page, Library context, other albums failed",
            Self::IndexFeed => "feed page, Index context",
            Self::FailedFeed => "feed page, failed Index request",
            Self::NameLevel => "name level page, Index data",
            Self::FailedNameLevel => "name level page, failed Index request",
            Self::Playlist => "playlist page",
            Self::SinglesGroup => "singles group page",
            Self::WindowGroup => "window group page",
        }
    }
}

/// The failure text of an Index request. A real failure text can hold a
/// URL, so the text holds one long word.
fn failure_text() -> String {
    format!("Index request failed for {LONG_TITLE}")
}

/// Phase 1: opens the page. The open sends Index requests. Each request
/// fails in the harness, and the failure replaces the page state when the
/// test runs the event loop.
fn open_page(app: &mut super::TopApp, page: PageCase, cx: &mut gpui::Context<super::TopApp>) {
    app.library
        .update(cx, |library, _| library.load_fit_fixtures());
    let entry = match page {
        PageCase::LibraryRelease => FrameNavigationEntry::Release(ReleaseKey::LibraryFeed(1)),
        PageCase::IndexRelease | PageCase::FailedRelease => {
            FrameNavigationEntry::Release(ReleaseKey::from_index_feed_guid("fit-index-feed"))
        }
        PageCase::LibraryTrack => FrameNavigationEntry::Track(TrackKey {
            release: Some(ReleaseKey::LibraryFeed(1)),
            item_guid: "fit-track-1".to_owned(),
        }),
        PageCase::IndexTrack | PageCase::FailedTrack => FrameNavigationEntry::Track(
            TrackKey::from_index_track_target(Some("fit-index-feed"), "fit-index-track"),
        ),
        PageCase::LibraryFeed
        | PageCase::LibraryFeedOtherAlbumsFailed
        | PageCase::IndexFeed
        | PageCase::FailedFeed => {
            FrameNavigationEntry::PublisherDetail("fit-index-feed".to_owned())
        }
        PageCase::NameLevel | PageCase::FailedNameLevel => {
            FrameNavigationEntry::ArtistName(ArtistNameKey::from_text(LONG_TITLE))
        }
        PageCase::Playlist => FrameNavigationEntry::PlaylistDetail(1),
        PageCase::SinglesGroup => {
            FrameNavigationEntry::SinglesGroup(crate::library::LibraryApp::fit_singles_group_key())
        }
        PageCase::WindowGroup => {
            let key = app
                .library
                .update(cx, |library, _| library.load_fit_window_group())
                .expect("the fixture rows make one window group");
            FrameNavigationEntry::WindowGroup(key)
        }
    };
    app.open_music_page(&entry, NavigationPathStart::NewPath, cx);
}

/// Phase 2: puts the long page data after the failures of phase 1. A
/// failure of a request in the harness would replace this data, so the test
/// sets it after the event loop ran.
fn put_page_data(app: &mut super::TopApp, page: PageCase, cx: &mut gpui::Context<super::TopApp>) {
    match page {
        PageCase::LibraryRelease | PageCase::SinglesGroup | PageCase::WindowGroup => {}
        PageCase::IndexRelease | PageCase::FailedRelease => put_index_release(app, page),
        PageCase::LibraryTrack => {
            // The in-memory database holds no track. The test mounts the
            // Library source and the Library track page by hand.
            app.track_page_source = Some(TrackPageSource::Library { track_id: 1 });
            app.library.update(cx, |library, cx| {
                library.select_track(&fit_fixtures::fit_track_row(1), cx);
            });
        }
        PageCase::IndexTrack | PageCase::FailedTrack => put_index_track(app, page),
        PageCase::LibraryFeed
        | PageCase::LibraryFeedOtherAlbumsFailed
        | PageCase::IndexFeed
        | PageCase::FailedFeed => put_feed(app, page),
        PageCase::NameLevel | PageCase::FailedNameLevel => put_name_level(app, page),
        PageCase::Playlist => {
            app.library
                .update(cx, |library, _| library.load_fit_playlist_page());
        }
    }
    cx.notify();
}

fn put_index_release(app: &mut super::TopApp, page: PageCase) {
    let feed_guid = "fit-index-feed".to_owned();
    app.index_feed_detail_state = Some(if matches!(page, PageCase::IndexRelease) {
        IndexFeedDetailState::Loaded {
            feed_guid,
            feed: Box::new(fit_fixtures::index_feed_view()),
        }
    } else {
        IndexFeedDetailState::Failed {
            feed_guid,
            message: failure_text(),
        }
    });
}

fn put_index_track(app: &mut super::TopApp, page: PageCase) {
    let target =
        TrackKey::from_index_track_target(Some("fit-index-feed"), "fit-index-track").index_target();
    let feed_guid = "fit-index-feed".to_owned();
    if matches!(page, PageCase::IndexTrack) {
        app.index_track_detail_state = Some(IndexTrackDetailState::Loaded {
            target,
            track: Box::new(fit_fixtures::index_track_view()),
        });
        app.index_track_feed_state = Some(IndexFeedDetailState::Loaded {
            feed_guid,
            feed: Box::new(fit_fixtures::index_feed_view()),
        });
    } else {
        app.index_track_detail_state = Some(IndexTrackDetailState::Failed {
            target,
            message: failure_text(),
        });
        app.index_track_feed_state = Some(IndexFeedDetailState::Failed {
            feed_guid,
            message: failure_text(),
        });
    }
}

fn put_feed(app: &mut super::TopApp, page: PageCase) {
    let publisher_feed_guid = "fit-index-feed".to_owned();
    app.publisher_page = Some(if matches!(page, PageCase::FailedFeed) {
        PublisherPageState::Failed {
            publisher_feed_guid,
            message: failure_text(),
        }
    } else {
        PublisherPageState::Loaded {
            publisher_feed_guid,
            facts: Box::new(fit_fixtures::publisher_page_facts(
                matches!(page, PageCase::LibraryFeedOtherAlbumsFailed).then(failure_text),
            )),
            context: if matches!(page, PageCase::IndexFeed) {
                PublisherPageContext::Index
            } else {
                PublisherPageContext::Library
            },
            matched_by_name: BTreeMap::new(),
        }
    });
}

fn put_name_level(app: &mut super::TopApp, page: PageCase) {
    let index = if matches!(page, PageCase::NameLevel) {
        NameLevelIndexState::Loaded {
            releases: vec![NameLevelIndexRelease {
                feed_guid: "fit-name-release".to_owned(),
                title: Some(LONG_TITLE.to_owned()),
                image_url: Some(format!("https://example.invalid/{LONG_TITLE}.jpg")),
                release_artist: Some(LONG_TITLE.to_owned()),
                episode_count: Some(38),
                newest_item_at: Some(1_700_000_000),
            }],
            more_available: false,
        }
    } else {
        NameLevelIndexState::Failed {
            detail: failure_text(),
        }
    };
    app.name_level_page = Some(NameLevelPageState::fit_fixture(
        ArtistNameKey::from_text(LONG_TITLE),
        index,
    ));
}

fn page_faults(width: gpui::Pixels, page: PageCase) -> (usize, Vec<String>, Vec<String>) {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let app_slot: Rc<RefCell<Option<Entity<super::TopApp>>>> = Rc::default();
    let slot = Rc::clone(&app_slot);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        *slot.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();

    let entity = app_slot.borrow().clone().expect("the window made TopApp");
    window.update(|_, cx| entity.update(cx, |app, cx| open_page(app, page, cx)));
    window.run_until_parked();
    window.update(|_, cx| entity.update(cx, |app, cx| put_page_data(app, page, cx)));
    let result = draw_and_read(window);
    let names = fit_probe::recorded_names();
    cx.quit();
    (result.0, result.1, names)
}

/// ADR 0097 Decision 2: the item pages fit at 390 px and 940 px.
#[test]
fn adr_0097_the_item_pages_fit_at_the_two_widths() {
    let pages = [
        PageCase::LibraryRelease,
        PageCase::IndexRelease,
        PageCase::FailedRelease,
        PageCase::LibraryTrack,
        PageCase::IndexTrack,
        PageCase::FailedTrack,
        PageCase::LibraryFeed,
        PageCase::LibraryFeedOtherAlbumsFailed,
        PageCase::IndexFeed,
        PageCase::FailedFeed,
        PageCase::NameLevel,
        PageCase::FailedNameLevel,
        PageCase::Playlist,
        PageCase::SinglesGroup,
        PageCase::WindowGroup,
    ];
    let known = known_faults();
    let mut seen = vec![false; known.len()];
    let mut failures = Vec::new();
    for width in WIDTHS {
        for page in pages {
            let (count, faults, names) = page_faults(width, page);
            let context = format!("{}, {} px", page.label(), f32::from(width));
            let mut found = Vec::new();
            if count == 0 {
                found.push(format!("{context}: no fit probe was recorded"));
            }
            if !names.iter().any(|name| name.contains(LONG_TITLE)) {
                found.push(format!(
                    "{context}: {NO_LONG_TITLE_PROBE} {LONG_TITLE}. \
                     The page text may not go through Label or Button (ADR 0097 Decision 4)."
                ));
            }
            found.extend(
                faults
                    .into_iter()
                    .map(|fault| format!("{context}:\n{fault}")),
            );
            for failure in found {
                let entry = known.iter().position(|fault| {
                    failure.starts_with(&format!("{}:", fault.context))
                        && failure.contains(&fault.fragment)
                });
                match entry {
                    Some(index) => seen[index] = true,
                    None => failures.push(failure),
                }
            }
        }
    }
    for (fault, seen) in known.iter().zip(seen) {
        if !seen {
            failures.push(format!(
                "The known fault \"{}\" of \"{}\" no longer occurs. \
                 Remove it from known_faults() in this file, and update {}.",
                fault.fragment, fault.context, fault.owner
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The start of the message when no probe holds the fixture text.
const NO_LONG_TITLE_PROBE: &str = "no probe recorded fixture text";

/// A fault that the test found and that an open task owns.
struct KnownFault {
    /// The page case and the width, as the failure message gives them.
    context: String,
    /// A part of the failure message that identifies the fault.
    fragment: String,
    /// The task that removes the fault.
    owner: &'static str,
}

/// The faults that the test found on 2026-12-04 (ADR 0097 task 003).
/// The test accepts each fault in this list. The test fails when a
/// different fault occurs. The test also fails when a fault in this list
/// does not occur, so that the list cannot keep a fault that is fixed.
fn known_faults() -> Vec<KnownFault> {
    const TASK_009: &str = "docs/tasks/adr-0097-task-009-item-page-headings-and-buttons-fit.md";
    const TASK_006: &str = "docs/tasks/adr-0097-task-006-each-text-and-control-records-a-probe.md";
    let fault = |context: &str, fragment: String, owner: &'static str| KnownFault {
        context: context.to_owned(),
        fragment,
        owner,
    };
    let breaks = |text: &str| format!("the label \"{text}\" breaks inside the word");
    let feed_title = format!("{LONG_TITLE} ({LONG_TITLE})");
    let mut faults = Vec::new();
    for context in [
        "feed page, Library context, 390 px",
        "feed page, Library context, other albums failed, 390 px",
        "feed page, Index context, 390 px",
    ] {
        faults.push(fault(context, breaks(&feed_title), TASK_009));
        faults.push(fault(context, breaks(LONG_TITLE), TASK_009));
    }
    for context in [
        "name level page, Index data, 390 px",
        "name level page, failed Index request, 390 px",
    ] {
        faults.push(fault(context, breaks(LONG_TITLE), TASK_009));
    }
    faults.push(fault(
        "singles group page, 390 px",
        breaks(&format!("Singles by {LONG_TITLE}")),
        TASK_009,
    ));
    faults.push(fault(
        "window group page, 390 px",
        breaks(&format!("{LONG_TITLE} · 4 singles")),
        TASK_009,
    ));
    for control in ["Check RSS", "Load into Show Cue"] {
        faults.push(fault(
            "playlist page, 390 px",
            format!("the text of the control \"{control}\" overflows"),
            TASK_009,
        ));
    }
    for context in ["playlist page, 390 px", "playlist page, 940 px"] {
        faults.push(fault(context, NO_LONG_TITLE_PROBE.to_owned(), TASK_006));
    }
    faults
}

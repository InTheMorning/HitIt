//! ADR 0097 phase 1: the fit check of the shell at the two widths of
//! musicindex ADR 0065 R-FIT-2.
//!
//! The test mounts `TopApp` with an in-memory database and no runtime host.
//! It draws the start page, then the Settings page, at each width. It also
//! mounts the list bar at the content width of each window width. The fit
//! probes of the shared primitives give the faults (ADR 0097 Decision 4).

mod item_pages;
mod list_pages;
mod overlays;
mod settings_and_recovery;

use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui::{
    div, size, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Pixels, Render,
    Styled, Window,
};

use super::TopApp;
use crate::theme_profile::ThemeProfile;
use crate::ui::composites::selection_action_bar::{
    list_bar_playlists, render_list_bar, ListBarCopy, ListBarHandler,
};
use crate::ui::composites::{status_bar, StatusBarSlots};
use crate::ui::layouts::{
    MUSIC_SIDEBAR_WIDTH, SHELL_TAB_BAR_BREAKPOINT, WINDOW_HEIGHT, WINDOW_MIN_WIDTH,
};
use crate::ui::primitives::fit_probe;
use crate::view_models::detail_selection::{
    singles_group_release_rows, DetailPageRows, DetailRowKey, DetailSelection, LibraryReleaseFacts,
    ListBarVm, ReleaseDownloaded,
};
use crate::view_models::list_page::{ListPageKey, ListPageState};
use crate::view_models::sidebar::SidebarDestination;
use crate::view_models::singles_group::{SinglesGroupPageEntryVm, SinglesGroupPageRowVm};
use crate::view_models::status_bar::{
    StatusBarDisplay, StatusEventAction, StatusEventDisplay, StatusItemDetail, StatusItemDisplay,
    StatusItemIcon, StatusItemKind,
};
use crate::view_models::workspace::ReleaseKey;

/// The two widths of the check (ADR 0097 Decision 2).
const WIDTHS: [Pixels; 2] = [WINDOW_MIN_WIDTH, SHELL_TAB_BAR_BREAKPOINT];

/// A title of 40 characters with no space, so that a fault cannot hide
/// behind a short name (ADR 0097 phase plan, Risks).
const LONG_TITLE: &str = "Supercalifragilisticexpialidociousness40";

fn init(cx: &mut gpui::App) {
    gpui_component::init(cx);
    crate::ui::primitives::primary_selection::init(cx);
    crate::ui::primitives::context_menu::init(cx);
    crate::ui::focus_ring::init(cx);
    crate::ui::theme_bridge::install_theme(
        ThemeProfile::default(),
        crate::config::UiScale::Medium.into(),
        cx,
    );
}

fn top_app(window: &mut Window, cx: &mut Context<TopApp>) -> TopApp {
    let conn = rusqlite::Connection::open_in_memory().expect("an in-memory database");
    crate::db::init_schema(&conn).expect("the schema");
    crate::db::migrate_schema(&conn).expect("the migrations");
    let dir = std::env::temp_dir().join("hitit-fit-check");
    let not_set = |field: &'static str| crate::config::ConfigFieldIssue {
        field,
        kind: crate::config::ConfigIssueKind::Missing,
        explanation: "The fit check sets no broadcast host.",
    };
    let broadcast = crate::config::BroadcastCapabilities {
        hosts: Ok(Vec::new()),
        selected_host: Ok(None),
        drop_directory: Ok(None),
        drop_file_target: Err(not_set("broadcast.drop_file_target")),
        encoder: Ok(None),
        selected_show_instance: None,
    };
    TopApp::new(
        Arc::new(Mutex::new(conn)),
        crate::media::ImageCache::new(dir.join("cache")),
        dir.join("config.toml"),
        "http://127.0.0.1:9".into(),
        Ok("http://127.0.0.1:9".into()),
        PathBuf::from(&dir).join("music"),
        PathBuf::from(&dir).join("audio"),
        Ok(None),
        broadcast,
        None,
        None,
        crate::config::UiScale::Medium,
        ThemeProfile::default(),
        crate::config::PlaybackDriver::Mpv,
        None,
        None,
        None,
        crate::application::session_lifecycle::SessionLifecycle::new(),
        window,
        cx,
    )
}

#[gpui::test]
fn adr_0130_failed_defaults_check_keeps_the_other_fields(cx: &mut gpui::TestAppContext) {
    use crate::config::UiScale;
    use crate::view_models::settings::SettingsContent;

    cx.update(init);
    let slot: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let entity_slot = Rc::clone(&slot);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let app = cx.new(|cx| top_app(window, cx));
        *entity_slot.borrow_mut() = Some(app.clone());
        gpui_component::Root::new(app, window, cx)
    });
    let app = slot.borrow().clone().unwrap();
    window.update(|window, cx| {
        app.update(cx, |app, cx| {
            let saved = [
                "https://node.example".into(),
                "https://override.example".into(),
                "https://art.example".into(),
                "https://lyrics.example".into(),
                "https://relay.example".into(),
            ];
            app.set_saved_node_fields(saved.clone(), window, cx);
            app.flac_path_input.update(cx, |input, cx| {
                input.set_value("/usr/bin/flac", window, cx);
            });
            app.set_ui_scale(UiScale::Large, window, cx);
            app.set_theme_profile(ThemeProfile::Light, window, cx);
            let theme = app.theme_profile;
            app.use_default_settings(window, cx);
            assert_eq!(
                app.node_inputs()
                    .map(|input| input.read(cx).value().to_string()),
                saved
            );
            assert_eq!(
                app.flac_path_input.read(cx).value().as_str(),
                "/usr/bin/flac"
            );
            assert_eq!(app.ui_scale, UiScale::Large);
            assert_eq!(app.theme_profile, theme);
            assert!(app
                .settings
                .node_field_error(SettingsContent::NodeAddress, &saved[0])
                .is_some());
        });
    });
}

#[gpui::test]
fn adr_0131_removal_actions_open_no_dialog(cx: &mut gpui::TestAppContext) {
    use crate::db::saved_searches::{insert_saved_search, StoredStartTab};
    use crate::view_models::search_page::SearchPageAction;
    use crate::view_models::workspace::NavigationPathStart;

    cx.update(init);
    let mut app = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        app = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    let app = app.unwrap();
    window.update(|window, cx| {
        app.update(cx, |app, cx| {
            let id = insert_saved_search(
                &app.conn.lock().unwrap(),
                "ambient",
                StoredStartTab::Tracks,
                1,
            )
            .unwrap();
            let search = app.library.update(cx, |library, _| {
                library.reload_saved_searches();
                library.saved_searches()[0].clone()
            });
            assert_eq!(search.id.0, id);
            app.handle_search_page_action(
                &SearchPageAction::DeleteSavedSearch(search.clone()),
                window,
                cx,
            );
            assert!(app.library.read(cx).saved_searches().is_empty());
            assert!(!gpui_component::WindowExt::has_active_dialog(window, cx));

            let entry = search.entry();
            app.open_music_page(&entry, NavigationPathStart::NewPath, cx);
            assert!(app.saved_search_page.as_ref().unwrap().results().is_none());
            app.undo_removal(None, cx);
            assert_eq!(app.current_music_entry(), Some(entry));
            assert!(app.saved_search_page.as_ref().unwrap().results().is_some());

            app.run_saved_search_header_action(
                crate::view_models::search_results::SavedSearchHeaderAction::Delete,
                window,
                cx,
            );
            assert!(app.library.read(cx).saved_searches().is_empty());
            assert!(!gpui_component::WindowExt::has_active_dialog(window, cx));

            app.conn
                .lock()
                .unwrap()
                .execute_batch(
                    "INSERT INTO feeds (id, feed_url) VALUES (1, 'https://example.test/feed');
                 INSERT INTO tracks (id, feed_id, item_guid) VALUES (1, 1, 'one');
                 INSERT INTO playlists (id, name) VALUES (1, 'One');
                 INSERT INTO playlist_tracks VALUES (1, 1, 0);",
                )
                .unwrap();
            app.library.update(cx, |library, cx| {
                library.remove_track_from_all_playlists(1, cx);
            });
            assert!(!gpui_component::WindowExt::has_active_dialog(window, cx));
        });
    });
}

/// The focused control can go away with its page or its row. The undo key
/// must still reach the root actions.
#[gpui::test]
fn adr_0131_undo_key_operates_after_the_focused_control_goes_away(cx: &mut gpui::TestAppContext) {
    use crate::app::AppTab;
    use crate::db::saved_searches::{insert_saved_search, StoredStartTab};
    use crate::view_models::search_page::SearchPageAction;

    cx.update(init);
    cx.update(crate::app::keyboard::install_key_bindings);
    let mut app = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        app = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    let app = app.unwrap();
    window.update(|window, cx| {
        app.update(cx, |app, cx| {
            insert_saved_search(
                &app.conn.lock().unwrap(),
                "ambient",
                StoredStartTab::Tracks,
                1,
            )
            .unwrap();
            let search = app.library.update(cx, |library, _| {
                library.reload_saved_searches();
                library.saved_searches()[0].clone()
            });
            app.handle_search_page_action(&SearchPageAction::DeleteSavedSearch(search), window, cx);
            assert!(app.library.read(cx).saved_searches().is_empty());
            app.select_tab(AppTab::Settings, window, cx);
            app.settings
                .dispatch(crate::view_models::settings::SettingsAction::SelectGroup(
                    crate::view_models::settings::SettingsGroup::Library,
                ));
            app.endpoint_input
                .update(cx, |input, cx| input.focus(window, cx));
        });
        window.draw(cx).clear(cx);
        app.update(cx, |app, cx| {
            assert!(app
                .endpoint_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window));
            // The Audio group has no such field, so the focused field goes away.
            app.settings
                .dispatch(crate::view_models::settings::SettingsAction::SelectGroup(
                    crate::view_models::settings::SettingsGroup::Audio,
                ));
            cx.notify();
        });
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
    window.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    let restored = window.update(|_, cx| app.read(cx).library.read(cx).saved_searches().len());
    assert_eq!(restored, 1, "ADR 0131: the undo key did not reach TopApp");
}

/// The probe count and the faults of the shell at `width`. `open` is the
/// sidebar destination that the test opens before the draw, if any.
fn shell_faults(width: Pixels, open: Option<SidebarDestination>) -> (usize, Vec<String>) {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let app: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let slot = Rc::clone(&app);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        *slot.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    if let Some(row) = open {
        let entity = app.borrow().clone().expect("the window made TopApp");
        window.update(|window, cx| {
            entity.update(cx, |app, cx| app.open_sidebar_row(row, window, cx));
        });
        window.run_until_parked();
    }
    let found = draw_and_read(window);
    cx.quit();
    found
}

fn draw_and_read(window: &mut gpui::VisualTestContext) -> (usize, Vec<String>) {
    fit_probe::clear();
    window.update(|window, cx| {
        let _ = window.draw(cx);
    });
    (fit_probe::count(), fit_probe::faults())
}

fn audio_group_faults(width: Pixels) -> (usize, Vec<String>) {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let app: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let slot = Rc::clone(&app);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        *slot.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    let entity = app.borrow().clone().expect("window creates the app");
    window.update(|_, cx| {
        entity.update(cx, |app, cx| {
            app.settings
                .dispatch(crate::view_models::settings::SettingsAction::SelectGroup(
                    crate::view_models::settings::SettingsGroup::Audio,
                ));
            cx.notify();
        });
    });
    window.run_until_parked();
    let found = draw_and_read(window);
    cx.quit();
    found
}

#[test]
fn adr_0097_audio_settings_fit_at_the_two_widths() {
    for width in WIDTHS {
        let (count, faults) = audio_group_faults(width);
        assert!(count > 0, "Audio Settings recorded no fit probes.");
        assert!(
            faults.is_empty(),
            "{} px:\n{}",
            f32::from(width),
            faults.join("\n")
        );
    }
}

fn single_row(id: i64) -> SinglesGroupPageEntryVm {
    let guid = format!("fit-check-single-{id}");
    SinglesGroupPageEntryVm::Library(Box::new(SinglesGroupPageRowVm {
        track: crate::db::TrackRow {
            id,
            feed_id: id,
            feed_guid: Some(guid.clone()),
            item_guid: guid.clone(),
            track_title: Some(LONG_TITLE.to_owned()),
            is_in_library: true,
            ..crate::db::TrackRow::default()
        },
        date_text: None,
        work: crate::view_models::library::TrackRowWork::Idle,
        key: ReleaseKey::FeedGuid(guid),
    }))
}

/// The list bar of a singles group page with its controls. In `Selecting`
/// one of two rows is selected, so the bar shows each selection action.
fn list_bar(selecting: bool) -> ListBarVm {
    let rows = DetailPageRows::Singles(singles_group_release_rows(
        &[single_row(5), single_row(6)],
        |key| {
            Some(LibraryReleaseFacts {
                feed_id: match key {
                    ReleaseKey::FeedGuid(guid) if guid.ends_with('5') => 5,
                    _ => 6,
                },
                downloaded: ReleaseDownloaded::EachTrack,
                download_active: false,
                removing: false,
            })
        },
    ));
    let mut selection = DetailSelection::new();
    if selecting {
        selection.toggle_mode();
        selection.toggle_row(&DetailRowKey::Release(ReleaseKey::FeedGuid(
            "fit-check-single-5".to_owned(),
        )));
    }
    let key = ListPageKey::SinglesGroup;
    ListBarVm::new(&rows, &selection)
        .expect("a singles group page has a list bar")
        .with_list_controls(key, ListPageState::default_for(key))
}

/// The list bar of a group page in a box as wide as the content column.
struct ListBarCase {
    content_width: Pixels,
    selecting: bool,
}

impl Render for ListBarCase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let handler: ListBarHandler = Rc::new(|_, _, _| {});
        let bar = render_list_bar(
            list_bar(self.selecting),
            &list_bar_playlists(Vec::new()),
            &handler,
            ListBarCopy::InFlow,
            cx,
        );
        div()
            .size_full()
            .font_family(crate::ui::fonts::FIGTREE_FAMILY)
            .child(div().w(self.content_width).overflow_hidden().child(bar))
    }
}

/// The content width of the window width `width`: the full width below the
/// breakpoint, and the width beside the sidebar at the breakpoint and above.
fn content_width(width: Pixels) -> Pixels {
    if width < SHELL_TAB_BAR_BREAKPOINT {
        width
    } else {
        width - MUSIC_SIDEBAR_WIDTH
    }
}

fn list_bar_faults(width: Pixels, selecting: bool) -> (usize, Vec<String>) {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let content_width = content_width(width);
    let (_, window) = cx.add_window_view(move |_, _| ListBarCase {
        content_width,
        selecting,
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    let found = draw_and_read(window);
    cx.quit();
    found
}

/// The status bar with a long event and each right side item, in a box as
/// wide as the window (ADR 0101 Decision 7).
struct StatusBarCase {
    width: Pixels,
}

fn status_bar_display() -> StatusBarDisplay {
    let item = |kind, id, icon, word: &str, detail| StatusItemDisplay {
        kind,
        id,
        icon,
        word: word.to_owned(),
        a11y_label: word.to_owned(),
        detail,
        enabled: true,
    };
    let words = format!("Removed \"{LONG_TITLE}\" from \"{LONG_TITLE}\".");
    StatusBarDisplay {
        id: "status-bar",
        event: Some(StatusEventDisplay {
            action: Some(StatusEventAction::undo(1, &words)),
            words,
            time_label: "08:01:01 UTC".to_owned(),
            a11y_label: "Recorded at 2027-01-15 08:01:01 UTC.".to_owned(),
        }),
        items: vec![
            item(
                StatusItemKind::Feed,
                "status-feed",
                StatusItemIcon::Feed,
                "2 feeds failed",
                StatusItemDetail::FeedCheck { playlist_id: 1 },
            ),
            item(
                StatusItemKind::Files,
                "status-files",
                StatusItemIcon::Files,
                "Update 12 files",
                StatusItemDetail::TagUpdatePopup,
            ),
            item(
                StatusItemKind::Reports,
                "status-reports",
                StatusItemIcon::Reports,
                "3 reports",
                StatusItemDetail::ReportsNotice,
            ),
            item(
                StatusItemKind::Show,
                "status-show",
                StatusItemIcon::Show,
                "Playing",
                StatusItemDetail::ShowSection,
            ),
        ],
    }
}

impl Render for StatusBarCase {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .font_family(crate::ui::fonts::FIGTREE_FAMILY)
            .child(
                div().w(self.width).overflow_hidden().child(status_bar(
                    status_bar_display(),
                    StatusBarSlots::new()
                        .on_open_item(|_, _, _| {})
                        .on_undo(|_, _, _| {}),
                )),
            )
    }
}

fn status_bar_faults(width: Pixels) -> (usize, Vec<String>) {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let (_, window) = cx.add_window_view(move |_, _| StatusBarCase { width });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    let found = draw_and_read(window);
    assert!(fit_probe::recorded_names()
        .iter()
        .any(|name| name == "Undo"));
    cx.quit();
    found
}

/// ADR 0097 §How This Decision Is Checked: the status bar, with a long event
/// text and each right side item, has no break inside a word, no edge cut
/// and no overflow at 390 px and at 940 px (ADR 0131 task 001, M7).
#[test]
fn adr_0131_the_status_bar_with_undo_fits_at_the_two_widths() {
    for width in WIDTHS {
        let (count, faults) = status_bar_faults(width);
        assert!(
            count > 0,
            "ADR 0097 Decision 4: the status bar recorded no fit probe."
        );
        assert!(
            faults.is_empty(),
            "at {} px:\n{}",
            f32::from(width),
            faults.join("\n")
        );
    }
}

/// ADR 0097 §How This Decision Is Checked: the shell has no break inside a
/// word, no edge cut and no overflow at 390 px and at 940 px.
#[test]
fn adr_0097_the_shell_fits_at_the_two_widths() {
    for width in WIDTHS {
        for open in [None, Some(SidebarDestination::Settings)] {
            let (count, faults) = shell_faults(width, open);
            assert!(
                count > 0,
                "ADR 0097 Decision 4: at {} px the shell ({open:?}) recorded no fit probe. \
                 Make sure that Label and Button add fit_probe::probe in a test binary.",
                f32::from(width)
            );
            assert!(faults.is_empty(), "{open:?}:\n{}", faults.join("\n"));
        }
    }
}

/// ADR 0097 §How This Decision Is Checked: the list bar fits the content
/// width of each window width, in `Normal` and in `Selecting`.
#[test]
fn adr_0097_the_list_bar_fits_at_the_two_widths() {
    for width in WIDTHS {
        for selecting in [false, true] {
            let (count, faults) = list_bar_faults(width, selecting);
            assert!(
                count > 0,
                "ADR 0097 Decision 4: the list bar recorded no fit probe."
            );
            assert!(
                faults.is_empty(),
                "selecting = {selecting}:\n{}",
                faults.join("\n")
            );
        }
    }
}

/// A fault that the test found and that an open task owns.
struct KnownFault {
    /// The page case and the width, as the failure message gives them.
    context: String,
    /// A part of the failure message that identifies the fault.
    fragment: String,
    /// The task that removes the fault.
    owner: &'static str,
}

/// Requires each fault to match one entry, and each entry to occur once.
fn assert_known_faults(found: Vec<String>, known: &[KnownFault]) {
    let mut seen = vec![false; known.len()];
    let mut failures = Vec::new();
    for failure in found {
        let entry = known.iter().position(|fault| {
            failure.starts_with(&format!("{}:", fault.context)) && failure.contains(&fault.fragment)
        });
        match entry {
            Some(index) if !seen[index] => seen[index] = true,
            _ => failures.push(failure),
        }
    }
    for (fault, seen) in known.iter().zip(seen) {
        if !seen {
            failures.push(format!(
                "The known fault \"{}\" of \"{}\" no longer occurs. \
                 Remove its known_faults() entry, and update {}.",
                fault.fragment, fault.context, fault.owner
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

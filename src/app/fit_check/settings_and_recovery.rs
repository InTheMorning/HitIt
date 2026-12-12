//! ADR 0097 task 004: fit checks for Settings, Show and recovery.

use std::{cell::RefCell, rc::Rc};

use gpui::{size, AppContext, Entity, Pixels};

use super::{assert_known_faults, draw_and_read, init, top_app, TopApp, LONG_TITLE, WIDTHS};
use crate::app::startup::StartupScreen;
use crate::presentation::{
    configuration_editor::ConfigurationEditor, database_tools::DatabaseTools,
};
use crate::ui::{layouts::WINDOW_HEIGHT, primitives::fit_probe};
use crate::view_models::{
    maintenance::{MaintenanceView, RecoveryPage},
    settings::{DiagnosticPage, SettingsAction, SettingsGroup},
    sidebar::SidebarDestination,
    startup::{
        correction::CorrectionAction,
        database::{DatabaseAction, DatabaseTask},
    },
};

#[derive(Clone, Copy, Debug)]
enum Surface {
    Group(SettingsGroup),
    Diagnostic(DiagnosticPage, MaintenanceView),
    Database(DatabaseTask, MaintenanceView),
    LoadedConfiguration(MaintenanceView),
    RestoreConfirmation(MaintenanceView),
    Show,
    Recovery(RecoveryPage, MaintenanceView),
    Drain,
}

fn long_text() -> String {
    format!("/fit-check/{}", "long-directory/".repeat(9))
}

fn put_studio_data(app: &mut TopApp, surface: Surface) {
    use crate::broadcast::studio::{FeedGrant, FeedList, Paired, StudioReply};
    if !matches!(surface, Surface::Group(SettingsGroup::Studio)) {
        return;
    }
    app.studio_settings.apply(
        &Ok(StudioReply::Feeds(FeedList {
            connection: Paired {
                address: "https://studio.example".into(),
                app_name: LONG_TITLE.into(),
                ..Paired::default()
            },
            feeds: vec![FeedGrant {
                feed_title: Some(LONG_TITLE.into()),
                live_value_origin: "https://relay.example".into(),
                ..FeedGrant::default()
            }],
        })),
        std::time::SystemTime::UNIX_EPOCH,
    );
}

fn put_data(
    app: &mut TopApp,
    surface: Surface,
    files: Option<&FileFixtures>,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<TopApp>,
) {
    let text = long_text();
    put_studio_data(app, surface);
    app.music_dir = text.clone().into();
    app.settings_status = format!("App could not read {text}");
    app.previous_session_report = text.clone();
    app.session_callback = Some(Rc::new(|_, _, _| {}));
    app.capability_vm =
        crate::view_models::startup::capabilities::CapabilityReportVm::setup_failures_fixture();
    app.capability_vm.check_message = Some(text.clone());
    app.endpoint_input.update(cx, |input, cx| {
        input.set_value(format!("https://example.invalid/{text}"), window, cx);
    });
    app.flac_path_input
        .update(cx, |input, cx| input.set_value(text.clone(), window, cx));
    app.configuration_editor = Some(cx.new(|cx| {
        let mut editor = ConfigurationEditor::new(
            None,
            Rc::new(|_, _, _| {}),
            app.log_frames.clone(),
            window,
            cx,
        );
        if let Surface::LoadedConfiguration(view) = surface {
            let files = files.expect("the loaded editor has temporary files");
            files.load_editor(&mut editor, window, cx);
            editor.vm.view = view;
        }
        editor.vm.report = text.clone();
        if let Surface::Diagnostic(_, view) = surface {
            editor.vm.view = view;
        }
        editor
    }));
    app.database_tools = Some(cx.new(|cx| {
        let mut tools = DatabaseTools::new(
            None,
            app.log_frames.clone(),
            Rc::new(|_, _, _| {}),
            window,
            cx,
        );
        tools.set_fit_inputs(&text, window, cx);
        if let Surface::RestoreConfirmation(view) = surface {
            let files = files.expect("restore review has temporary files");
            files.review_restore(&mut tools, window, cx);
            tools.vm.view = view;
        }
        tools.vm.report = text.clone();
        match surface {
            Surface::Database(task, view) => {
                tools.vm.select_task(task);
                tools.vm.view = view;
            }
            Surface::Diagnostic(_, view) => tools.vm.view = view,
            _ => {}
        }
        tools
    }));
    match surface {
        Surface::Group(group) => {
            app.settings_action(SettingsAction::SelectGroup(group), window, cx);
        }
        Surface::Diagnostic(page, view) => {
            app.settings_action(
                SettingsAction::SelectGroup(SettingsGroup::Diagnostics),
                window,
                cx,
            );
            app.settings_action(SettingsAction::SelectDiagnostic(page), window, cx);
            app.settings_action(SettingsAction::SelectView(view), window, cx);
        }
        Surface::Database(_, _) | Surface::RestoreConfirmation(_) => {
            app.settings_action(
                SettingsAction::SelectGroup(SettingsGroup::Diagnostics),
                window,
                cx,
            );
            app.settings_action(
                SettingsAction::SelectDiagnostic(DiagnosticPage::Database),
                window,
                cx,
            );
        }
        Surface::LoadedConfiguration(_) => {
            app.settings_action(
                SettingsAction::SelectGroup(SettingsGroup::Diagnostics),
                window,
                cx,
            );
            app.settings_action(
                SettingsAction::SelectDiagnostic(DiagnosticPage::Configuration),
                window,
                cx,
            );
        }
        Surface::Show => put_show_data(app, text),
        Surface::Recovery(_, _) | Surface::Drain => unreachable!("StartupScreen owns this surface"),
    }
    cx.notify();
}

fn put_show_data(app: &mut TopApp, text: String) {
    use crate::view_models::show::{
        ShowCardKind, ShowInstanceOption, ShowPlayer, ShowPlayerDisplay, SourceReachabilityDisplay,
        SourceReachabilityState, SourceSectionDisplay,
    };
    app.show_page.source = Some(SourceSectionDisplay {
        title: "Source",
        summary: LONG_TITLE.into(),
        host_name: LONG_TITLE.into(),
        reachability: SourceReachabilityDisplay {
            state: SourceReachabilityState::Unknown,
            label: "Unknown",
            detail: "No host was checked.",
        },
        readiness: None,
        player: Some(ShowPlayerDisplay {
            player: ShowPlayer::Mixxx,
            options: vec![ShowInstanceOption {
                name: LONG_TITLE.into(),
                private: false,
                selected: true,
            }],
            instance_text: format!("Selected show instance: {LONG_TITLE}"),
            mixxx_note: None,
            refusal: None,
        }),
    });
    app.show_page = app.show_page.clone().show_card_detail(ShowCardKind::Source);
    // ADR 0063 task 006: section fixtures must also supply their card summaries.
    app.show_page.cards = [
        ShowCardKind::Source,
        ShowCardKind::LiveMetadata,
        ShowCardKind::Stream,
    ]
    .into_iter()
    .map(|kind| crate::view_models::show::ShowCardDisplay {
        kind,
        title: kind.title(),
        state_label: "Unknown".into(),
        state: crate::view_models::show::ShowCardStateKind::Unknown,
        primary: LONG_TITLE.into(),
        secondary: text.clone(),
        a11y_label: format!("{}, Unknown, {LONG_TITLE}, {text}", kind.title()),
    })
    .collect();
    app.show_page.title = LONG_TITLE;
    app.show_page.status_message = Some(text.clone());
    app.show_page.log_pane.open = true;
    app.show_page.log_pane.unit_name = LONG_TITLE.to_owned();
    app.show_page.log_pane.text = text;
    app.show_page.log_pane.line_count = 1;
    app.show_page.log_pane.line_count_label = "1 line".into();
}

/// Temporary files stay alive until the surface has been drawn.
struct FileFixtures {
    _temp: tempfile::TempDir,
    config: std::path::PathBuf,
    source: std::path::PathBuf,
    backup: std::path::PathBuf,
    preservation: std::path::PathBuf,
}

impl FileFixtures {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join(LONG_TITLE.repeat(3));
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("configured.sqlite");
        let backup = directory.join("chosen.sqlite");
        let config = directory.join("config.toml");
        let preservation = directory.join("preserved");
        drop(crate::db::open_db(&source).unwrap());
        drop(crate::db::open_db(&backup).unwrap());
        std::fs::write(&config, format!(
            "music_dir = '{}'\ndb_path = '{}'\nmusicindex_endpoint = 'https://example.invalid/{}'\n",
            directory.display(), source.display(), LONG_TITLE.repeat(3)
        )).unwrap();
        Self {
            _temp: temp,
            config,
            source,
            backup,
            preservation,
        }
    }

    fn load_editor(
        &self,
        editor: &mut ConfigurationEditor,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<ConfigurationEditor>,
    ) {
        editor.vm.worker_available = true;
        let (generation, command) = editor
            .vm
            .begin(CorrectionAction::Load, self.config.clone())
            .expect("the editor can load the temporary configuration");
        editor.vm.complete(generation, command.execute());
        assert!(editor.vm.source.is_some(), "the configuration was loaded");
        editor.open_for(
            crate::config::correction::CorrectionField("musicindex_endpoint"),
            window,
            cx,
        );
        assert!(editor.vm.editor_open());
    }

    fn review_restore(
        &self,
        tools: &mut DatabaseTools,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<DatabaseTools>,
    ) {
        tools.vm.worker_available = true;
        tools.vm.session_generation = 42;
        tools.set_fit_inputs(self.source.to_str().unwrap(), window, cx);
        tools.vm.restore_source = self.backup.display().to_string();
        tools.vm.destination = self.preservation.display().to_string();
        tools.vm.select_task(DatabaseTask::Restore);
        let (generation, command) = tools
            .vm
            .begin(DatabaseAction::ReviewRestore, self.config.clone())
            .expect("the temporary backup can be reviewed");
        tools.vm.complete(generation, command.execute());
        assert!(tools.vm.restore_confirmation().is_some());
        assert!(!self.preservation.exists());
    }
}

fn app_faults(width: Pixels, surface: Surface) -> (usize, Vec<String>) {
    let files = matches!(
        surface,
        Surface::LoadedConfiguration(_) | Surface::RestoreConfirmation(_)
    )
    .then(FileFixtures::new);
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let slot: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let output = Rc::clone(&slot);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        *output.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    let entity = slot.borrow().clone().expect("the window made TopApp");
    window.update(|window, cx| {
        entity.update(cx, |app, cx| {
            app.open_sidebar_row(
                if matches!(surface, Surface::Show) {
                    SidebarDestination::Show
                } else {
                    SidebarDestination::Settings
                },
                window,
                cx,
            );
        });
    });
    window.run_until_parked();
    window.update(|window, cx| {
        entity.update(cx, |app, cx| {
            put_data(app, surface, files.as_ref(), window, cx);
        });
    });
    let result = draw_and_read(window);
    if matches!(surface, Surface::Show) {
        // ADR 0063 task 006 permits full content width when it is below 320 px.
        let grid = window
            .debug_bounds("show-card-grid")
            .expect("the card grid");
        let padding = window.update(|_, cx| crate::ui::tokens::Spacing::XL.scaled(cx));
        let minimum = gpui::px(320.0).min(grid.size.width - padding - padding);
        for id in [
            "show-card-source",
            "show-card-live-metadata",
            "show-card-stream",
        ] {
            let bounds = window.debug_bounds(id).expect("the Show card is mounted");
            assert!(bounds.size.width >= minimum, "{id}: {bounds:?}");
        }
        if width == WIDTHS[0] {
            let card = window.debug_bounds("show-card-source").unwrap();
            let panel = window.debug_bounds("show-detail-panel").unwrap();
            assert!(panel.top() >= card.bottom());
            assert!(panel.size.height > Pixels::ZERO);
            assert!(panel.size.width >= gpui::px(320.0));
        }
    }
    cx.quit();
    result
}

fn recovery_faults(width: Pixels, surface: Surface) -> (usize, Vec<String>) {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| {
            let (page, view) = match surface {
                Surface::Recovery(page, view) => (page, view),
                Surface::Drain => (RecoveryPage::Startup, MaintenanceView::Report),
                _ => unreachable!("TopApp owns this surface"),
            };
            StartupScreen::fit_fixture(
                page,
                view,
                matches!(surface, Surface::Drain),
                &long_text(),
                window,
                cx,
            )
        });
        gpui_component::Root::new(entity, window, cx)
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    let result = draw_and_read(window);
    cx.quit();
    result
}

/// ADR 0097 Decision 2: check each independent surface at both widths.
#[test]
fn adr_0097_settings_show_and_recovery_fit_at_the_two_widths() {
    let mut surfaces: Vec<_> = SettingsGroup::ALL.into_iter().map(Surface::Group).collect();
    for view in [MaintenanceView::Instructions, MaintenanceView::Report] {
        surfaces.extend([
            Surface::LoadedConfiguration(view),
            Surface::RestoreConfirmation(view),
        ]);
        surfaces.extend(
            DiagnosticPage::ALL
                .into_iter()
                .map(|page| Surface::Diagnostic(page, view)),
        );
        surfaces.extend(
            [
                DatabaseTask::Check,
                DatabaseTask::Backup,
                DatabaseTask::Preserve,
                DatabaseTask::Restore,
                DatabaseTask::Repair,
            ]
            .into_iter()
            .map(|task| Surface::Database(task, view)),
        );
        surfaces.extend(
            [
                RecoveryPage::Startup,
                RecoveryPage::Configuration,
                RecoveryPage::Database,
            ]
            .into_iter()
            .map(|page| Surface::Recovery(page, view)),
        );
    }
    surfaces.extend([Surface::Show, Surface::Drain]);
    let mut failures = Vec::new();
    for width in WIDTHS {
        for &surface in &surfaces {
            let (count, faults) = if matches!(surface, Surface::Recovery(_, _) | Surface::Drain) {
                recovery_faults(width, surface)
            } else {
                app_faults(width, surface)
            };
            let context = format!("{surface:?}, {} px", f32::from(width));
            if count == 0 {
                failures.push(format!("{context}: no fit probe was recorded"));
            }
            failures.extend(
                faults
                    .into_iter()
                    .map(|fault| format!("{context}:\n{fault}")),
            );
        }
    }
    assert_known_faults(failures, &[]);
}

/// ADR 0123 Decision 3: rendering the sheet must not read the mounted app again.
#[test]
fn adr_0123_pairing_sheet_renders_while_the_app_is_mounted() {
    use gpui_component::WindowExt as _;

    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let app: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let slot = Rc::clone(&app);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        *slot.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    window.run_until_parked();
    let app = app.borrow().clone().expect("the mounted app");
    window.update(|window, cx| {
        app.update(cx, |app, cx| app.open_studio_pairing(false, window, cx));
    });
    window.run_until_parked();
    let (count, _) = draw_and_read(window);
    assert!(count > 0);
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    window.update(|window, cx| {
        app.update(cx, |app, _| {
            app.studio_pairing = None;
        });
        window.close_dialog(cx);
    });
    cx.quit();
}

/// ADR 0123 Decision 2 and ADR 0118 Decision 1: five tabs fit at XL and 390 px.
#[test]
fn adr_0123_five_settings_tabs_fit_at_xl_and_the_narrow_width() {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(init);
    let app: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let slot = Rc::clone(&app);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| top_app(window, cx));
        *slot.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    let app = app.borrow().clone().expect("the mounted app");
    window.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.open_sidebar_row(SidebarDestination::Settings, window, cx);
            app.settings
                .dispatch(SettingsAction::SelectGroup(SettingsGroup::Studio));
            app.set_ui_scale(crate::config::UiScale::XLarge, window, cx);
        });
    });
    window.simulate_resize(size(WIDTHS[0], crate::ui::layouts::WINDOW_HEIGHT));
    window.run_until_parked();
    let (count, faults) = draw_and_read(window);
    assert!(count > 0);
    let tabs = ["General", "Audio", "Library", "Studio", "Diagnostics"];
    let faults: Vec<_> = faults
        .into_iter()
        .filter(|fault| tabs.iter().any(|tab| fault.contains(&format!("\"{tab}\""))))
        .collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    cx.quit();
}

/// ADR 0123 Decision 6: each live item state uses the mounted Show panel.
#[test]
fn adr_0123_live_item_controls_record_fit_probes_at_both_widths() {
    for width in WIDTHS {
        for status in ["", "pending", "live"] {
            let mut cx = fit_probe::figtree_test_context();
            cx.update(init);
            let (_, window) = cx.add_window_view(move |window, cx| {
                let app = cx.new(|cx| {
                    let mut app = top_app(window, cx);
                    super::overlays::put_studio_show(&mut app, status);
                    app
                });
                gpui_component::Root::new(app, window, cx)
            });
            window.simulate_resize(size(width, crate::ui::layouts::WINDOW_HEIGHT));
            window.run_until_parked();
            let (count, faults) = draw_and_read(window);
            assert!(count > 0);
            let studio_faults: Vec<_> = faults
                .into_iter()
                .filter(|fault| {
                    [
                        "Show feed:",
                        "Prepare Live Item",
                        "All Live Items",
                        "Start in Studio",
                        "End in Studio",
                    ]
                    .iter()
                    .any(|label| fault.contains(label))
                })
                .collect();
            assert!(
                studio_faults.is_empty(),
                "{status}, {width:?}: {studio_faults:?}"
            );
            cx.quit();
        }
    }
}

struct StudioShowStub {
    items: Vec<crate::broadcast::studio::LiveItem>,
    calls: std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>,
    window_thread: std::thread::ThreadId,
}

impl crate::broadcast::studio::StudioPort for StudioShowStub {
    fn execute(
        &mut self,
        command: crate::broadcast::studio::StudioCommand,
    ) -> crate::runtime::studio_live_items::StudioResult {
        use crate::broadcast::studio::{
            LiveItemList, ShowStatus, StudioCommand, StudioReply, WriteResult,
        };
        assert_ne!(self.window_thread, std::thread::current().id());
        match command {
            StudioCommand::ListLiveItems { grant_id } => {
                assert_eq!(grant_id, 7);
                self.calls.lock().unwrap().push("list");
                Ok(StudioReply::LiveItems(LiveItemList {
                    items: self.items.clone(),
                }))
            }
            StudioCommand::SetStatus {
                grant_id,
                guid,
                status,
            } => {
                assert_eq!(grant_id, 7);
                assert_eq!(guid, "item-0");
                self.calls.lock().unwrap().push("status");
                self.items[0].status = match status {
                    ShowStatus::Live => "live",
                    ShowStatus::Ended => "ended",
                }
                .into();
                Ok(StudioReply::Written(WriteResult::default()))
            }
            StudioCommand::Delete { grant_id, guid } => {
                assert_eq!(grant_id, 7);
                self.calls.lock().unwrap().push("delete");
                self.items.retain(|item| item.guid != guid);
                Ok(StudioReply::Written(WriteResult::default()))
            }
            other => panic!("Unexpected Studio command: {other:?}"),
        }
    }
}

fn wait_studio_show(app: &Entity<TopApp>, window: &mut gpui::VisualTestContext) {
    for _ in 0..500 {
        window.run_until_parked();
        if !app.read_with(window, |app, _| app.studio_settings.running) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("The Studio stub did not finish.");
}

#[test]
fn adr_0123_confirmed_writes_read_the_list_and_report_each_worker_result() {
    use crate::view_models::show::studio::StudioShowAction;
    let mut cx = fit_probe::figtree_test_context();
    cx.update(|cx| {
        init(cx);
        cx.set_reduce_motion(true);
    });
    let app: Rc<RefCell<Option<Entity<TopApp>>>> = Rc::default();
    let slot = Rc::clone(&app);
    let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let stub_calls = std::sync::Arc::clone(&calls);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let entity = cx.new(|cx| {
            let mut app = top_app(window, cx);
            super::overlays::put_studio_show(&mut app, "pending");
            let host = crate::presentation::RuntimeHost::new().unwrap();
            {
                let _enter = host.handle().enter();
                app.studio_worker = Some(crate::runtime::studio_live_items::spawn(
                    StudioShowStub {
                        items: app.studio_show.items.clone(),
                        calls: stub_calls,
                        window_thread: std::thread::current().id(),
                    },
                    app.command_runner.session(),
                ));
            }
            app.runtime_host = Some(host);
            app
        });
        *slot.borrow_mut() = Some(entity.clone());
        gpui_component::Root::new(entity, window, cx)
    });
    let app = app.borrow().clone().unwrap();
    window.run_until_parked();
    for action in [
        StudioShowAction::Start,
        StudioShowAction::End,
        StudioShowAction::Delete,
    ] {
        window.update(|window, cx| {
            app.update(cx, |app, cx| {
                app.studio_show_action(action, Some("item-0"), window, cx);
            });
        });
        window.run_until_parked();
        let cancel = window.debug_bounds("studio-cancel").expect("Cancel draws");
        window.simulate_click(cancel.center(), gpui::Modifiers::default());
        window.run_until_parked();
        let before = calls.lock().unwrap().len();
        window.update(|window, cx| {
            app.update(cx, |app, cx| {
                app.studio_show_action(action, Some("item-0"), window, cx);
            });
        });
        window.run_until_parked();
        assert_eq!(calls.lock().unwrap().len(), before);
        let confirm = window
            .debug_bounds("studio-confirm")
            .expect("Confirm draws");
        window.simulate_click(confirm.center(), gpui::Modifiers::default());
        wait_studio_show(&app, window);
        assert_eq!(calls.lock().unwrap().len(), before + 2);
        assert_eq!(calls.lock().unwrap().last(), Some(&"list"));
    }
    app.read_with(window, |app, _| {
        assert!(app
            .studio_show
            .items
            .iter()
            .all(|item| item.guid != "item-0"));
        let reports: Vec<_> = app
            .app_events
            .iter()
            .filter(|event| event.owner == crate::view_models::app_events::AppEventOwner::Studio)
            .collect();
        assert_eq!(reports.len(), 6);
        assert!(reports.iter().all(
            |event| event.words.contains("Studio completed the request.")
                && event.words.contains(LONG_TITLE)
        ));
        assert!(app.studio_show.read_at.is_some());
    });
    cx.quit();
}

//! Platform shortcuts and the macOS menu bar (ADR 0125 Decision 3).
//!
//! GPUI exposes platform menus as action-backed menu items. This module keeps
//! the app-menu contract centralized so standard macOS commands stay visible
//! and pick up their key equivalents from the same keymap as the rest of the
//! application.
//!
//! `NavigateBack` and `NavigateForward` are ADR 0046 Task 015's frame-history
//! keys, added by the operator's decision of 2026-10-02. They are app menu
//! commands only in the sense that they share this module's binding table
//! and platform split. They carry no macOS menu bar item (the task's own
//! Exclusions name "no menu").

use std::borrow::Cow;

use gpui::{actions, App, Context, KeyBinding, Menu, MenuItem, SystemMenuType, Window};

use super::{
    keyboard::platform_keystroke, search_selection::SearchPageSlot, AppTab, TopApp,
    WorkspaceScreenMount,
};
use crate::localization;
use crate::view_models::list_page::{ListBarControlsVm, ListPageKey, ListView};
use crate::view_models::view_menu::{view_menu, ViewMenuVm};
use crate::view_models::workspace::{FrameNavigationEntry, MusicDestination};

/// Context predicate that keeps a macOS Back or Forward bind out of a
/// focused text box, so the box keeps its own key at the same keystroke
/// (ADR 0046 Task 015, operator decision 2026-10-02). `Input` is the
/// context name gpui-base's input state sets on its text box
/// (`gpui-base-0.6.1/src/input/base/state.rs`, constant `CONTEXT`).
const TEXT_BOX_EXCLUDED_CONTEXT: &str = "!Input";

actions!(
    hitit,
    [
        OpenPreferences,
        ViewAsRows,
        ViewAsTiles,
        HideApp,
        HideOtherApps,
        ShowAllApps,
        QuitApp,
        NavigateBack,
        NavigateForward,
    ]
);

/// Selects an entry of the current sort menu (ADR 0125 Decision 3).
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = hitit, no_json)]
pub(super) struct ViewSort {
    pub(super) index: usize,
}

#[derive(Clone, Copy)]
enum ViewMenuTarget {
    Library(ListPageKey),
    Search(SearchPageSlot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum AppMenuCommand {
    OpenPreferences,
    HideApp,
    HideOtherApps,
    QuitApp,
    NavigateBack,
    NavigateForward,
}

impl AppMenuCommand {
    fn label(self) -> &'static str {
        match self {
            Self::OpenPreferences => localization::label("shell-app-menu-settings"),
            Self::HideApp => localization::label("shell-app-menu-hide"),
            Self::HideOtherApps => localization::label("shell-app-menu-hide-others"),
            Self::QuitApp => localization::label("shell-app-menu-quit"),
            Self::NavigateBack => crate::view_models::app_toolbar::back_label(),
            Self::NavigateForward => crate::view_models::app_toolbar::forward_label(),
        }
    }
}

/// Keystroke data for one binding spec entry.
///
/// `Shared` keeps every original binding's shape: one keystroke, converted
/// for the current platform by [`platform_keystroke`], with no context.
/// `PerPlatform` is for a bind whose macOS keystroke and context differ from
/// its keystroke and context on every other platform (ADR 0046 Task 015).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AppMenuKeystroke {
    /// One keystroke, run through [`platform_keystroke`].
    Shared(&'static str),
    /// A distinct keystroke and context for macOS, and for every other
    /// platform.
    PerPlatform {
        macos_keystroke: &'static str,
        macos_context: Option<&'static str>,
        other_keystroke: &'static str,
        other_context: Option<&'static str>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppMenuBindingSpec {
    pub(super) command: AppMenuCommand,
    pub(super) keys: AppMenuKeystroke,
}

pub(super) const APP_MENU_BINDING_SPECS: &[AppMenuBindingSpec] = &[
    AppMenuBindingSpec {
        command: AppMenuCommand::OpenPreferences,
        keys: AppMenuKeystroke::Shared("cmd-,"),
    },
    AppMenuBindingSpec {
        command: AppMenuCommand::HideApp,
        keys: AppMenuKeystroke::Shared("cmd-h"),
    },
    AppMenuBindingSpec {
        command: AppMenuCommand::HideOtherApps,
        keys: AppMenuKeystroke::Shared("cmd-alt-h"),
    },
    AppMenuBindingSpec {
        command: AppMenuCommand::QuitApp,
        keys: AppMenuKeystroke::Shared("cmd-q"),
    },
    AppMenuBindingSpec {
        command: AppMenuCommand::NavigateBack,
        keys: AppMenuKeystroke::PerPlatform {
            macos_keystroke: "cmd-[",
            macos_context: Some(TEXT_BOX_EXCLUDED_CONTEXT),
            other_keystroke: "alt-left",
            other_context: None,
        },
    },
    AppMenuBindingSpec {
        command: AppMenuCommand::NavigateForward,
        keys: AppMenuKeystroke::PerPlatform {
            macos_keystroke: "cmd-]",
            macos_context: Some(TEXT_BOX_EXCLUDED_CONTEXT),
            other_keystroke: "alt-right",
            other_context: None,
        },
    },
];

pub(super) fn install_app_menu(cx: &mut App) {
    cx.bind_keys(app_menu_key_bindings());
    cx.on_action(handle_quit_app);
    if cfg!(target_os = "macos") {
        cx.on_action(handle_hide_app);
        cx.on_action(handle_hide_other_apps);
        cx.on_action(handle_show_all_apps);
        cx.set_menus(app_menus(&view_menu(None)));
    }
}

fn app_menu_key_bindings() -> Vec<KeyBinding> {
    app_menu_key_bindings_for_platform(cfg!(target_os = "macos"))
}

pub(super) fn app_menu_key_bindings_for_platform(is_macos: bool) -> Vec<KeyBinding> {
    APP_MENU_BINDING_SPECS
        .iter()
        .filter(|spec| {
            is_macos
                || matches!(
                    spec.command,
                    AppMenuCommand::OpenPreferences
                        | AppMenuCommand::QuitApp
                        | AppMenuCommand::NavigateBack
                        | AppMenuCommand::NavigateForward
                )
        })
        .map(|spec| spec.key_binding(is_macos))
        .collect()
}

fn app_menus(view: &ViewMenuVm) -> Vec<Menu> {
    vec![
        Menu {
            name: localization::label("shell-app-menu-name").into(),
            disabled: false,
            items: vec![
                MenuItem::action(AppMenuCommand::OpenPreferences.label(), OpenPreferences),
                MenuItem::separator(),
                MenuItem::os_submenu(
                    localization::label("shell-app-menu-services"),
                    SystemMenuType::Services,
                ),
                MenuItem::separator(),
                MenuItem::action(AppMenuCommand::HideApp.label(), HideApp),
                MenuItem::action(AppMenuCommand::HideOtherApps.label(), HideOtherApps),
                MenuItem::action(localization::label("shell-app-menu-show-all"), ShowAllApps),
                MenuItem::separator(),
                MenuItem::action(AppMenuCommand::QuitApp.label(), QuitApp),
            ],
        },
        Menu {
            name: localization::label("shell-view-menu-name").into(),
            disabled: false,
            items: vec![
                MenuItem::action(view.rows.label, ViewAsRows)
                    .checked(view.rows.checked)
                    .disabled(view.rows.disabled),
                MenuItem::action(view.tiles.label, ViewAsTiles)
                    .checked(view.tiles.checked)
                    .disabled(view.tiles.disabled),
                MenuItem::separator(),
                MenuItem::submenu(
                    Menu::new(view.sort_label)
                        .disabled(view.sort_disabled)
                        .items(view.sort_options.iter().enumerate().map(|(index, option)| {
                            MenuItem::action(option.label, ViewSort { index })
                                .checked(option.selected)
                        })),
                ),
            ],
        },
    ]
}

impl AppMenuBindingSpec {
    fn key_binding(&self, is_macos: bool) -> KeyBinding {
        let (keystroke, context): (Cow<'_, str>, Option<&'static str>) = match self.keys {
            AppMenuKeystroke::Shared(keystroke) => (platform_keystroke(keystroke, is_macos), None),
            AppMenuKeystroke::PerPlatform {
                macos_keystroke,
                macos_context,
                ..
            } if is_macos => (Cow::Borrowed(macos_keystroke), macos_context),
            AppMenuKeystroke::PerPlatform {
                other_keystroke,
                other_context,
                ..
            } => (Cow::Borrowed(other_keystroke), other_context),
        };
        let keystroke = keystroke.as_ref();
        match self.command {
            AppMenuCommand::OpenPreferences => KeyBinding::new(keystroke, OpenPreferences, context),
            AppMenuCommand::HideApp => KeyBinding::new(keystroke, HideApp, context),
            AppMenuCommand::HideOtherApps => KeyBinding::new(keystroke, HideOtherApps, context),
            AppMenuCommand::QuitApp => KeyBinding::new(keystroke, QuitApp, context),
            AppMenuCommand::NavigateBack => KeyBinding::new(keystroke, NavigateBack, context),
            AppMenuCommand::NavigateForward => KeyBinding::new(keystroke, NavigateForward, context),
        }
    }
}

impl TopApp {
    fn view_menu_target(&self, cx: &App) -> Option<ViewMenuTarget> {
        if self.active_workspace_screen_mount() != WorkspaceScreenMount::Music {
            return None;
        }
        let nav = self
            .workspace_layout
            .frame_nav(self.content_list_frame_id()?)?;
        let entry = nav.current();
        if entry.opens_detail_page() {
            return match entry {
                FrameNavigationEntry::SavedSearch { .. } => {
                    Some(ViewMenuTarget::Search(SearchPageSlot::SavedSearch))
                }
                _ => None,
            };
        }
        if nav.active_search_query().is_some() && self.search_results_detail.is_some() {
            return Some(ViewMenuTarget::Search(SearchPageSlot::ToolbarSearch));
        }
        let key = match self.library.read(cx).active_destination() {
            MusicDestination::Releases => ListPageKey::Releases,
            MusicDestination::Artists => ListPageKey::Artists,
            MusicDestination::Playlists => ListPageKey::MyPlaylists,
            MusicDestination::PublicPlaylists => ListPageKey::PublicPlaylists,
            MusicDestination::Live => ListPageKey::Live,
            MusicDestination::Search | MusicDestination::Inbox => return None,
        };
        Some(ViewMenuTarget::Library(key))
    }

    pub(super) fn current_view_menu(&self, cx: &App) -> ViewMenuVm {
        let controls = match self.view_menu_target(cx) {
            Some(ViewMenuTarget::Library(key)) => {
                Some(self.library.read(cx).view_menu_controls(key))
            }
            Some(ViewMenuTarget::Search(slot)) => self
                .search_page(slot)
                .map(|page| ListBarControlsVm::new(page.list_key(), page.list_state())),
            None => None,
        };
        view_menu(controls.as_ref())
    }

    pub(super) fn sync_view_menu(&mut self, cx: &mut Context<Self>) {
        if !cfg!(target_os = "macos") {
            return;
        }
        let menu = self.current_view_menu(cx);
        if self.last_view_menu.as_ref() != Some(&menu) {
            cx.set_menus(app_menus(&menu));
            self.last_view_menu = Some(menu);
        }
    }

    fn set_menu_view(&mut self, view: ListView, cx: &mut Context<Self>) {
        let menu = self.current_view_menu(cx);
        if menu.rows.disabled {
            return;
        }
        if let Some(ViewMenuTarget::Library(key)) = self.view_menu_target(cx) {
            self.library
                .update(cx, |library, cx| library.set_list_view(key, view, cx));
            cx.notify();
        }
    }

    pub(super) fn handle_view_as_rows(
        &mut self,
        _: &ViewAsRows,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_menu_view(ListView::Rows, cx);
    }

    pub(super) fn handle_view_as_tiles(
        &mut self,
        _: &ViewAsTiles,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_menu_view(ListView::Tiles, cx);
    }

    pub(super) fn handle_view_sort(
        &mut self,
        action: &ViewSort,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let menu = self.current_view_menu(cx);
        let Some(option) = menu.sort_options.get(action.index) else {
            return;
        };
        match self.view_menu_target(cx) {
            Some(ViewMenuTarget::Library(key)) => {
                self.library.update(cx, |library, cx| {
                    library.set_list_order(key, option.sort, option.reversed, cx);
                });
                cx.notify();
            }
            Some(ViewMenuTarget::Search(slot)) => {
                self.set_search_list_order(slot, option.sort, option.reversed, cx);
            }
            None => {}
        }
    }

    pub(super) fn handle_open_preferences(
        &mut self,
        _: &OpenPreferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_tab(AppTab::Settings, window, cx);
    }

    /// Routes the Back key to the same path the Back button uses (ADR 0046
    /// Task 015). The key does nothing when Back has no history, because
    /// `handle_content_list_back_select` itself does nothing then.
    pub(super) fn handle_navigate_back(
        &mut self,
        _: &NavigateBack,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.handle_content_list_back_select(cx);
    }

    /// Routes the Forward key to the same path the Forward button uses (ADR
    /// 0046 Task 015). The key does nothing when Forward has no history,
    /// because `handle_content_list_forward_select` itself does nothing
    /// then.
    pub(super) fn handle_navigate_forward(
        &mut self,
        _: &NavigateForward,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.handle_content_list_forward_select(cx);
    }
}

fn handle_hide_app(_: &HideApp, cx: &mut App) {
    cx.hide();
}

fn handle_hide_other_apps(_: &HideOtherApps, cx: &mut App) {
    cx.hide_other_apps();
}

fn handle_show_all_apps(_: &ShowAllApps, cx: &mut App) {
    cx.unhide_other_apps();
}

fn handle_quit_app(_: &QuitApp, cx: &mut App) {
    cx.quit();
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn adr_0125_menu_preserves_labels_checks_and_disabled_state() {
        use crate::view_models::list_page::ListPageState;
        let controls = ListBarControlsVm::new(
            ListPageKey::Releases,
            ListPageState {
                view: ListView::Tiles,
                ..ListPageState::default_for(ListPageKey::Releases)
            },
        );
        let display = view_menu(Some(&controls));
        let menus = app_menus(&display);
        assert_eq!(menus.len(), 2);
        assert_eq!(menus[1].name.as_ref(), "View");
        assert!(!menus[1].items[0].is_checked());
        assert!(menus[1].items[1].is_checked());
        let MenuItem::Submenu(sort) = &menus[1].items[3] else {
            panic!("Sort By must be a submenu");
        };
        assert_eq!(sort.name.as_ref(), "Sort By");
        assert_eq!(sort.items.len(), display.sort_options.len());
        for (index, (item, option)) in sort.items.iter().zip(&display.sort_options).enumerate() {
            let MenuItem::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } = item
            else {
                panic!("sort entry must be an action");
            };
            assert_eq!(name.as_ref(), option.label);
            assert_eq!(*checked, option.selected);
            assert!(!disabled);
            assert_eq!(
                action.as_any().downcast_ref::<ViewSort>(),
                Some(&ViewSort { index })
            );
        }
        let menus = app_menus(&view_menu(None));
        for index in [0, 1, 3] {
            assert!(menus[1].items[index].is_disabled());
        }
        let MenuItem::Action { name, .. } = &menus[0].items[0] else {
            panic!("Settings must be an action");
        };
        assert_eq!(name.as_ref(), "Settings…");
        assert!(APP_MENU_BINDING_SPECS
            .iter()
            .any(|spec| spec.command.label() == "Settings…"
                && spec.keys == AppMenuKeystroke::Shared("cmd-,")));
    }

    #[test]
    fn app_menu_binding_specs_cover_standard_app_menu_commands() {
        let commands = APP_MENU_BINDING_SPECS
            .iter()
            .map(|spec| spec.command)
            .collect::<BTreeSet<_>>();

        for command in [
            AppMenuCommand::OpenPreferences,
            AppMenuCommand::HideApp,
            AppMenuCommand::HideOtherApps,
            AppMenuCommand::QuitApp,
        ] {
            assert!(
                commands.contains(&command),
                "missing app-menu binding for {command:?}"
            );
        }
    }

    #[test]
    fn app_menu_uses_standard_macos_key_equivalents() {
        let keys = APP_MENU_BINDING_SPECS
            .iter()
            .filter_map(|spec| match spec.keys {
                AppMenuKeystroke::Shared(keystroke) => Some((spec.command, keystroke)),
                AppMenuKeystroke::PerPlatform { .. } => None,
            })
            .collect::<BTreeSet<_>>();

        assert!(keys.contains(&(AppMenuCommand::OpenPreferences, "cmd-,")));
        assert!(keys.contains(&(AppMenuCommand::HideApp, "cmd-h")));
        assert!(keys.contains(&(AppMenuCommand::HideOtherApps, "cmd-alt-h")));
        assert!(keys.contains(&(AppMenuCommand::QuitApp, "cmd-q")));
    }

    #[test]
    fn app_menu_key_bindings_build_gpui_bindings() {
        let expected = if cfg!(target_os = "macos") { 6 } else { 4 };
        assert_eq!(app_menu_key_bindings().len(), expected);
    }

    #[test]
    fn adr_0067_hide_commands_remain_macos_only() {
        for is_macos in [false, true] {
            let bindings = app_menu_key_bindings_for_platform(is_macos);
            assert_eq!(bindings.len(), if is_macos { 6 } else { 4 });
            assert_eq!(
                bindings
                    .iter()
                    .any(|binding| binding.action().as_any().is::<HideApp>()),
                is_macos,
                "ADR 0067: Hide must not claim Ctrl+H on Linux"
            );
            assert_eq!(
                bindings
                    .iter()
                    .any(|binding| binding.action().as_any().is::<HideOtherApps>()),
                is_macos
            );
        }
    }

    fn assert_action<A: gpui::Action>(
        keymap: &gpui::Keymap,
        key: &str,
        contexts: &[gpui::KeyContext],
    ) {
        let (bindings, pending) = keymap.bindings_for_input(
            &[gpui::Keystroke::parse(key).expect("test key parses")],
            contexts,
        );
        assert!(!pending, "{key} must be a complete shortcut");
        assert!(
            bindings
                .first()
                .is_some_and(|binding| binding.action().as_any().is::<A>()),
            "ADR 0046 Task 015: {key} must resolve first to {}",
            std::any::type_name::<A>()
        );
    }

    fn active_pane_context() -> Vec<gpui::KeyContext> {
        vec![gpui::KeyContext::parse("ActivePane").expect("test context parses")]
    }

    fn active_pane_with_input_context() -> Vec<gpui::KeyContext> {
        vec![
            gpui::KeyContext::parse("ActivePane").expect("test context parses"),
            gpui::KeyContext::parse("Input").expect("test context parses"),
        ]
    }

    /// R15-04 (ADR 0046 Task 015): the macOS pair resolves to Back and
    /// Forward outside a text box.
    #[test]
    fn adr_0046_forward_macos_navigation_bindings_resolve_outside_a_text_box() {
        let mut keymap = gpui::Keymap::default();
        keymap.add_bindings(app_menu_key_bindings_for_platform(true));

        assert_action::<NavigateBack>(&keymap, "cmd-[", &active_pane_context());
        assert_action::<NavigateForward>(&keymap, "cmd-]", &active_pane_context());
    }

    /// R15-04 (ADR 0046 Task 015): the macOS pair carries the negated
    /// `Input` context, so a focused text box keeps its own `cmd-[` and
    /// `cmd-]` keys (here stood in by `gpui_component::input::Outdent` and
    /// `Indent`, the same actions gpui-base's own text box binds at these
    /// keystrokes).
    #[test]
    fn adr_0046_forward_macos_navigation_bindings_stay_out_of_a_text_box() {
        let mut keymap = gpui::Keymap::default();
        keymap.add_bindings([
            KeyBinding::new("cmd-[", gpui_component::input::Outdent, Some("Input")),
            KeyBinding::new("cmd-]", gpui_component::input::Indent, Some("Input")),
        ]);
        keymap.add_bindings(app_menu_key_bindings_for_platform(true));

        let text_box_context = active_pane_with_input_context();
        assert_action::<gpui_component::input::Outdent>(&keymap, "cmd-[", &text_box_context);
        assert_action::<gpui_component::input::Indent>(&keymap, "cmd-]", &text_box_context);
    }

    /// R15-04 (ADR 0046 Task 015): the pair for every other platform
    /// resolves to Back and Forward, both outside and inside a text box.
    /// This system's own text box moves by word on `ctrl-left`/`ctrl-right`,
    /// not `alt-left`/`alt-right`, so this pair carries no context.
    #[test]
    fn adr_0046_forward_other_platform_navigation_bindings_resolve_in_and_out_of_a_text_box() {
        let mut keymap = gpui::Keymap::default();
        keymap.add_bindings(app_menu_key_bindings_for_platform(false));

        for contexts in [active_pane_context(), active_pane_with_input_context()] {
            assert_action::<NavigateBack>(&keymap, "alt-left", &contexts);
            assert_action::<NavigateForward>(&keymap, "alt-right", &contexts);
        }
    }

    /// R15-04 (ADR 0046 Task 015): the new Back and Forward keystrokes
    /// repeat no keystroke the app's own key bindings already use, on
    /// either platform.
    #[test]
    fn adr_0046_forward_navigation_keys_do_not_duplicate_an_existing_app_binding() {
        use super::super::keyboard::APP_KEY_BINDING_SPECS;

        for is_macos in [false, true] {
            let mut keystrokes: Vec<String> = APP_KEY_BINDING_SPECS
                .iter()
                .map(|spec| platform_keystroke(spec.keystroke, is_macos).into_owned())
                .collect();
            keystrokes.extend(APP_MENU_BINDING_SPECS.iter().map(|spec| match spec.keys {
                AppMenuKeystroke::Shared(keystroke) => {
                    platform_keystroke(keystroke, is_macos).into_owned()
                }
                AppMenuKeystroke::PerPlatform {
                    macos_keystroke,
                    other_keystroke,
                    ..
                } => {
                    if is_macos {
                        macos_keystroke.to_string()
                    } else {
                        other_keystroke.to_string()
                    }
                }
            }));

            let unique = keystrokes.iter().cloned().collect::<BTreeSet<_>>();
            assert_eq!(
                unique.len(),
                keystrokes.len(),
                "ADR 0046 Task 015: a binding keystroke repeats on {}: {:?}",
                if is_macos {
                    "macOS"
                } else {
                    "the other platforms"
                },
                keystrokes
            );
        }
    }
}

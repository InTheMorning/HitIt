//! The menu bar view choices of the visible Music list (ADR 0125 Decision 3).

#![warn(clippy::pedantic)]

use crate::localization;

use super::list_page::{ListBarControlsVm, ListSortOptionVm, ListView};

/// One view choice in the menu bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ViewMenuItemVm {
    pub(crate) label: &'static str,
    pub(crate) checked: bool,
    pub(crate) disabled: bool,
}

/// The View menu uses the same choices as the visible list controls.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ViewMenuVm {
    pub(crate) rows: ViewMenuItemVm,
    pub(crate) tiles: ViewMenuItemVm,
    pub(crate) sort_label: &'static str,
    pub(crate) sort_disabled: bool,
    pub(crate) sort_options: Vec<ListSortOptionVm>,
}

/// Gives disabled items when no list controls are visible.
pub(crate) fn view_menu(controls: Option<&ListBarControlsVm>) -> ViewMenuVm {
    let view = controls.and_then(|controls| controls.view.as_ref());
    let sort = controls.and_then(|controls| controls.sort.as_ref());
    let item = |label, requested| ViewMenuItemVm {
        label,
        checked: view.is_some_and(|view| {
            view.options
                .iter()
                .any(|option| option.view == requested && option.selected)
        }),
        disabled: view.is_none(),
    };
    ViewMenuVm {
        rows: item(localization::label("shell-view-menu-rows"), ListView::Rows),
        tiles: item(
            localization::label("shell-view-menu-tiles"),
            ListView::Tiles,
        ),
        sort_label: localization::label("shell-view-menu-sort"),
        sort_disabled: sort.is_none(),
        sort_options: sort.map_or_else(Vec::new, |sort| sort.options.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_models::list_page::{ListPageKey, ListPageState, ListSort};

    #[test]
    fn adr_0125_menu_uses_the_list_view_and_sort_options() {
        let controls = ListBarControlsVm::new(
            ListPageKey::Releases,
            ListPageState {
                view: ListView::Tiles,
                sort: Some(ListSort::Newest),
                ..ListPageState::default_for(ListPageKey::Releases)
            },
        );
        let menu = view_menu(Some(&controls));
        assert!(menu.tiles.checked);
        assert!(!menu.rows.checked);
        assert!(!menu.tiles.disabled && !menu.rows.disabled && !menu.sort_disabled);
        assert_eq!(menu.sort_options, controls.sort.unwrap().options);
    }

    #[test]
    fn adr_0125_item_page_disables_each_menu_choice() {
        let menu = view_menu(None);
        assert!(menu.rows.disabled && menu.tiles.disabled && menu.sort_disabled);
        assert!(!menu.rows.checked && !menu.tiles.checked);
        assert!(menu.sort_options.is_empty());
    }

    #[test]
    fn adr_0125_my_playlists_has_views_without_sort() {
        let controls = ListBarControlsVm::new(
            ListPageKey::MyPlaylists,
            ListPageState::default_for(ListPageKey::MyPlaylists),
        );
        let menu = view_menu(Some(&controls));
        assert!(!menu.rows.disabled && !menu.tiles.disabled);
        assert!(menu.sort_disabled);
        assert!(menu.sort_options.is_empty());
    }

    #[test]
    fn adr_0125_results_has_sort_without_views() {
        let controls = ListBarControlsVm::new(
            ListPageKey::Results,
            ListPageState::default_for(ListPageKey::Results),
        );
        assert!(controls.view.is_none());
        let menu = view_menu(Some(&controls));
        assert!(menu.rows.disabled && menu.tiles.disabled);
        assert!(!menu.sort_disabled);
    }
}

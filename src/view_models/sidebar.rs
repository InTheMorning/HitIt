//! Sidebar rows (ADR 0089 Decision 1).
//!
//! The sidebar is one list with no group labels. It holds the upper
//! destinations, a separator, then the lower rows: Show, Inbox and Settings.
//! This module owns the rows, their labels, counts and selected state. It
//! also owns the shell form and the narrow tab bar (ADR 0089 Decision 1), which
//! hold the same rows. It carries no renderer type. The renderer maps each
//! semantic icon to a named icon.

#![warn(clippy::pedantic)]

use crate::localization;

use super::workspace::MusicDestination;

/// One sidebar row (ADR 0089 Decision 1). A Music destination is one of the
/// rows. Show and Settings are screen mounts, so they are not
/// `MusicDestination` values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SidebarDestination {
    Search,
    Releases,
    Artists,
    MyPlaylists,
    PublicPlaylists,
    Live,
    Show,
    Inbox,
    Settings,
}

impl SidebarDestination {
    /// Every row, in sidebar order.
    pub(crate) const ALL: [Self; 9] = [
        Self::Search,
        Self::Releases,
        Self::Artists,
        Self::MyPlaylists,
        Self::PublicPlaylists,
        Self::Live,
        Self::Show,
        Self::Inbox,
        Self::Settings,
    ];

    /// The Music destination that this row opens, or `None` for Show and
    /// Settings.
    #[must_use]
    pub(crate) const fn music_destination(self) -> Option<MusicDestination> {
        match self {
            Self::Search => Some(MusicDestination::Search),
            Self::Releases => Some(MusicDestination::Releases),
            Self::Artists => Some(MusicDestination::Artists),
            Self::MyPlaylists => Some(MusicDestination::Playlists),
            Self::PublicPlaylists => Some(MusicDestination::PublicPlaylists),
            Self::Live => Some(MusicDestination::Live),
            Self::Inbox => Some(MusicDestination::Inbox),
            Self::Show | Self::Settings => None,
        }
    }

    /// The row of a Music destination.
    #[must_use]
    pub(crate) const fn for_music(destination: MusicDestination) -> Self {
        match destination {
            MusicDestination::Search => Self::Search,
            MusicDestination::Releases => Self::Releases,
            MusicDestination::Artists => Self::Artists,
            MusicDestination::Playlists => Self::MyPlaylists,
            MusicDestination::PublicPlaylists => Self::PublicPlaylists,
            MusicDestination::Live => Self::Live,
            MusicDestination::Inbox => Self::Inbox,
        }
    }
}

/// The semantic icon of a sidebar row (ADR 0084 Decision 1, ADR 0089
/// Decision 1). The renderer maps each name to a named `IconName`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SidebarIcon {
    Search,
    Release,
    Artist,
    Playlist,
    PublicPlaylist,
    Live,
    Warning,
    Show,
    Settings,
}

/// Display data for one sidebar row (ADR 0089 Decision 1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SidebarRowVm {
    /// The row's destination.
    pub(crate) destination: SidebarDestination,
    /// Stable element id.
    pub(crate) element_id: &'static str,
    /// The row's icon.
    pub(crate) icon: SidebarIcon,
    /// The visible row name.
    pub(crate) label: &'static str,
    /// The accessibility label, with the count when the row has one.
    pub(crate) a11y_label: String,
    /// The row's count, when it has one (Inbox and My playlists).
    pub(crate) count: Option<usize>,
    /// Whether the row is the destination of the current screen.
    pub(crate) selected: bool,
    /// Whether the icon shows an attention mark. The tooltip and the
    /// accessibility label give the count in text too.
    pub(crate) shows_attention_mark: bool,
    /// The row opens its destination while a dragged track stays over it
    /// (ADR 0101 Decision 6, task 008).
    pub(crate) spring_loaded: bool,
}

/// One entry of the sidebar: a row, or the line that follows the upper rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SidebarEntryVm {
    Row(SidebarRowVm),
    Separator,
}

/// The counts that the sidebar rows show. The Library stores them from its
/// own state, so the render path runs no query.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SidebarCounts {
    /// The items that need a decision in the Inbox (ADR 0089 Decision 3).
    pub(crate) inbox: usize,
    /// Playlists of the curator.
    pub(crate) playlists: usize,
}

/// The sidebar view model (ADR 0089 Decision 1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SidebarVm {
    entries: Vec<SidebarEntryVm>,
}

impl SidebarVm {
    /// Gives the sidebar entries in order. `selected` is the row of the
    /// current screen, or `None` when no row is selected.
    #[must_use]
    pub(crate) fn new(counts: SidebarCounts, selected: Option<SidebarDestination>) -> Self {
        let upper = [
            SidebarDestination::Search,
            SidebarDestination::Releases,
            SidebarDestination::Artists,
            SidebarDestination::MyPlaylists,
            SidebarDestination::PublicPlaylists,
            SidebarDestination::Live,
        ];
        let lower = [
            SidebarDestination::Show,
            SidebarDestination::Inbox,
            SidebarDestination::Settings,
        ];
        let mut entries: Vec<SidebarEntryVm> = upper
            .into_iter()
            .map(|destination| SidebarEntryVm::Row(row(destination, counts, selected)))
            .collect();
        entries.push(SidebarEntryVm::Separator);
        entries.extend(
            lower
                .into_iter()
                .map(|destination| SidebarEntryVm::Row(row(destination, counts, selected))),
        );
        Self { entries }
    }

    /// The entries in sidebar order.
    #[must_use]
    pub(crate) fn entries(&self) -> &[SidebarEntryVm] {
        &self.entries
    }

    /// The rows in sidebar order, without the separator.
    pub(crate) fn rows(&self) -> impl Iterator<Item = &SidebarRowVm> {
        self.entries.iter().filter_map(|entry| match entry {
            SidebarEntryVm::Row(row) => Some(row),
            SidebarEntryVm::Separator => None,
        })
    }
}

/// The form of the shell (ADR 0089 Decision 1). A narrow window replaces the
/// sidebar with the tab bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ShellForm {
    /// The sidebar sits beside the content.
    Sidebar,
    /// The tab bar sits at the bottom of the window, and no sidebar shows.
    TabBar,
}

/// Gives the shell form of a window width. A width below the breakpoint gives
/// the tab bar. A width at or above it gives the sidebar.
#[must_use]
pub(crate) fn shell_form(width_px: f32, breakpoint_px: f32) -> ShellForm {
    if width_px < breakpoint_px {
        ShellForm::TabBar
    } else {
        ShellForm::Sidebar
    }
}

/// One tab of the narrow tab bar (ADR 0089 Decision 1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TabBarItemVm {
    /// The destination that the tab opens.
    pub(crate) destination: SidebarDestination,
    /// Stable element id.
    pub(crate) element_id: &'static str,
    /// The tab's icon.
    pub(crate) icon: SidebarIcon,
    /// The visible word, with the count when the tab has one.
    pub(crate) label: String,
    /// The accessibility label, with the count in words.
    pub(crate) a11y_label: String,
    /// Whether the tab is the destination of the current screen.
    pub(crate) selected: bool,
}

/// The narrow tab bar view model (ADR 0089 Decision 1). It holds Search,
/// Releases, Show and Inbox, then More. More opens a menu with the other rows
/// of the sidebar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TabBarVm {
    items: Vec<TabBarItemVm>,
    more_rows: Vec<SidebarRowVm>,
    more_selected: bool,
}

impl TabBarVm {
    /// The tabs that stay on the bar, in sidebar order.
    const TABS: [SidebarDestination; 4] = [
        SidebarDestination::Search,
        SidebarDestination::Releases,
        SidebarDestination::Show,
        SidebarDestination::Inbox,
    ];

    /// The rows that the More menu holds, in sidebar order.
    const MORE: [SidebarDestination; 5] = [
        SidebarDestination::Artists,
        SidebarDestination::MyPlaylists,
        SidebarDestination::PublicPlaylists,
        SidebarDestination::Live,
        SidebarDestination::Settings,
    ];

    /// Gives the tab bar of a sidebar. Each tab and each menu row keeps its
    /// selected state, and More is selected when a menu row is selected.
    #[must_use]
    pub(crate) fn new(sidebar: &SidebarVm) -> Self {
        let rows: Vec<&SidebarRowVm> = sidebar.rows().collect();
        let row_of = |destination: SidebarDestination| -> SidebarRowVm {
            rows.iter()
                .find(|row| row.destination == destination)
                .map(|row| (*row).clone())
                .expect("the sidebar holds every destination")
        };
        let items = Self::TABS
            .into_iter()
            .map(|destination| {
                let row = row_of(destination);
                TabBarItemVm {
                    destination,
                    element_id: row.element_id,
                    icon: row.icon,
                    label: match row.count {
                        Some(count) => localization::message(
                            "shell-tab-bar-count",
                            &[("destination", row.label.into()), ("count", count.into())],
                        ),
                        None => row.label.to_owned(),
                    },
                    a11y_label: row.a11y_label,
                    selected: row.selected,
                }
            })
            .collect();
        let more_rows: Vec<SidebarRowVm> = Self::MORE.into_iter().map(row_of).collect();
        let more_selected = more_rows.iter().any(|row| row.selected);
        Self {
            items,
            more_rows,
            more_selected,
        }
    }

    /// The tabs of the bar, before More.
    #[must_use]
    pub(crate) fn items(&self) -> &[TabBarItemVm] {
        &self.items
    }

    /// The rows of the More menu, in sidebar order.
    #[must_use]
    pub(crate) fn more_rows(&self) -> &[SidebarRowVm] {
        &self.more_rows
    }

    /// Whether More is the selected tab, because a menu row is selected.
    #[must_use]
    pub(crate) const fn more_selected(&self) -> bool {
        self.more_selected
    }
}

fn row(
    destination: SidebarDestination,
    counts: SidebarCounts,
    selected: Option<SidebarDestination>,
) -> SidebarRowVm {
    // A count of zero shows nothing. Each count names its own items: the
    // items that need a decision for the Inbox, playlists for My playlists.
    let count = match destination {
        SidebarDestination::Inbox => Some(counts.inbox),
        SidebarDestination::MyPlaylists => Some(counts.playlists),
        SidebarDestination::Search
        | SidebarDestination::Releases
        | SidebarDestination::Artists
        | SidebarDestination::PublicPlaylists
        | SidebarDestination::Live
        | SidebarDestination::Show
        | SidebarDestination::Settings => None,
    }
    .filter(|count| *count > 0);
    let label = label(destination);
    let a11y_label = count.map_or_else(|| label.to_owned(), |count| count_text(destination, count));
    SidebarRowVm {
        destination,
        element_id: element_id(destination),
        icon: icon(destination),
        label,
        a11y_label,
        count,
        selected: selected == Some(destination),
        shows_attention_mark: matches!(destination, SidebarDestination::Inbox) && count.is_some(),
        spring_loaded: matches!(destination, SidebarDestination::MyPlaylists),
    }
}

/// The sentence of a row with a count. The Inbox names its decisions in
/// words, so its count does not rely on color alone (ADR 0089 Decision 3).
fn count_text(destination: SidebarDestination, count: usize) -> String {
    match destination {
        SidebarDestination::Inbox => {
            localization::message("shell-sidebar-inbox-count", &[("count", count.into())])
        }
        SidebarDestination::MyPlaylists => {
            localization::message("shell-sidebar-playlist-count", &[("count", count.into())])
        }
        _ => label(destination).to_owned(),
    }
}

pub(crate) fn label(destination: SidebarDestination) -> &'static str {
    match destination {
        SidebarDestination::Search => localization::label("shell-sidebar-search"),
        SidebarDestination::Releases => localization::label("shell-sidebar-releases"),
        SidebarDestination::Artists => localization::label("shell-sidebar-artists"),
        SidebarDestination::MyPlaylists => localization::label("shell-sidebar-my-playlists"),
        SidebarDestination::PublicPlaylists => {
            localization::label("shell-sidebar-public-playlists")
        }
        SidebarDestination::Live => localization::label("shell-sidebar-live"),
        SidebarDestination::Inbox => localization::label("shell-sidebar-inbox"),
        SidebarDestination::Show => localization::label("shell-sidebar-show"),
        SidebarDestination::Settings => localization::label("shell-sidebar-settings"),
    }
}

const fn element_id(destination: SidebarDestination) -> &'static str {
    match destination {
        SidebarDestination::Search => "music-destination-search",
        SidebarDestination::Releases => "music-destination-releases",
        SidebarDestination::Artists => "music-destination-artists",
        SidebarDestination::MyPlaylists => "music-destination-playlists",
        SidebarDestination::PublicPlaylists => "music-destination-public-playlists",
        SidebarDestination::Live => "music-destination-live",
        SidebarDestination::Inbox => "music-destination-inbox",
        SidebarDestination::Show => "sidebar-show",
        SidebarDestination::Settings => "sidebar-settings",
    }
}

const fn icon(destination: SidebarDestination) -> SidebarIcon {
    match destination {
        SidebarDestination::Search => SidebarIcon::Search,
        SidebarDestination::Releases => SidebarIcon::Release,
        SidebarDestination::Artists => SidebarIcon::Artist,
        SidebarDestination::MyPlaylists => SidebarIcon::Playlist,
        SidebarDestination::PublicPlaylists => SidebarIcon::PublicPlaylist,
        SidebarDestination::Live => SidebarIcon::Live,
        SidebarDestination::Inbox => SidebarIcon::Warning,
        SidebarDestination::Show => SidebarIcon::Show,
        SidebarDestination::Settings => SidebarIcon::Settings,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn adr_0162_sidebar_and_tabs_give_complete_count_labels() {
        for (count, inbox, playlists, tab) in [
            (0, "Inbox", "My playlists", "Inbox"),
            (
                1,
                "Inbox, 1 item needs a decision",
                "My playlists, 1 playlist",
                "Inbox 1",
            ),
            (
                2,
                "Inbox, 2 items need a decision",
                "My playlists, 2 playlists",
                "Inbox 2",
            ),
        ] {
            let sidebar = SidebarVm::new(
                SidebarCounts {
                    inbox: count,
                    playlists: count,
                },
                None,
            );
            for (destination, expected) in [
                (SidebarDestination::Inbox, inbox),
                (SidebarDestination::MyPlaylists, playlists),
            ] {
                let row = sidebar
                    .rows()
                    .find(|row| row.destination == destination)
                    .unwrap();
                assert_eq!(row.a11y_label, expected);
            }
            let tabs = TabBarVm::new(&sidebar);
            let item = tabs
                .items()
                .iter()
                .find(|item| item.destination == SidebarDestination::Inbox)
                .unwrap();
            assert_eq!(item.label, tab);
        }
    }

    use super::*;

    fn rows(vm: &SidebarVm) -> impl Iterator<Item = &SidebarRowVm> {
        vm.entries().iter().filter_map(|entry| match entry {
            SidebarEntryVm::Row(row) => Some(row),
            SidebarEntryVm::Separator => None,
        })
    }

    fn labels(vm: &SidebarVm) -> Vec<String> {
        vm.entries()
            .iter()
            .map(|entry| match entry {
                SidebarEntryVm::Row(row) => row.label.to_owned(),
                SidebarEntryVm::Separator => "---".to_owned(),
            })
            .collect()
    }

    /// ADR 0089 Decision 1: the full sidebar sequence. This is the guard of
    /// the sidebar. A later destination changes this sequence in the same
    /// change.
    #[test]
    fn adr_0089_sidebar_sequence_equals_decision_1() {
        let vm = SidebarVm::new(SidebarCounts::default(), None);
        assert_eq!(
            labels(&vm),
            [
                "Search",
                "Releases",
                "Artists",
                "My playlists",
                "Public playlists",
                "Live",
                "---",
                "Show",
                "Inbox",
                "Settings",
            ]
        );
    }

    #[test]
    fn sidebar_selected_row_follows_the_given_destination() {
        let vm = SidebarVm::new(SidebarCounts::default(), Some(SidebarDestination::Show));
        let selected: Vec<_> = rows(&vm)
            .filter(|row| row.selected)
            .map(|row| row.destination)
            .collect();
        assert_eq!(selected, [SidebarDestination::Show]);
    }

    /// ADR 0089 Decision 3: the Inbox count is the sum of its items, and its
    /// accessibility label is a sentence.
    #[test]
    fn adr_0089_inbox_count_shows_only_when_positive_and_reads_as_a_sentence() {
        let counts = SidebarCounts {
            inbox: 4,
            playlists: 0,
        };
        let vm = SidebarVm::new(counts, None);
        let inbox = rows(&vm)
            .find(|row| row.destination == SidebarDestination::Inbox)
            .expect("Inbox row");
        assert_eq!(inbox.count, Some(4));
        assert!(inbox.shows_attention_mark);
        assert_eq!(inbox.a11y_label, "Inbox, 4 items need a decision");
        let playlists = rows(&vm)
            .find(|row| row.destination == SidebarDestination::MyPlaylists)
            .expect("My playlists row");
        assert_eq!(playlists.count, None);

        let one = SidebarVm::new(
            SidebarCounts {
                inbox: 1,
                playlists: 0,
            },
            None,
        );
        let inbox = rows(&one)
            .find(|row| row.destination == SidebarDestination::Inbox)
            .expect("Inbox row");
        assert_eq!(inbox.a11y_label, "Inbox, 1 item needs a decision");

        let empty = SidebarVm::new(SidebarCounts::default(), None);
        let inbox = rows(&empty)
            .find(|row| row.destination == SidebarDestination::Inbox)
            .expect("Inbox row");
        assert_eq!(inbox.count, None);
        assert!(!inbox.shows_attention_mark);
        assert_eq!(inbox.a11y_label, "Inbox");
    }

    #[test]
    fn sidebar_destination_round_trips_music_destinations() {
        for destination in [
            MusicDestination::Search,
            MusicDestination::Releases,
            MusicDestination::Artists,
            MusicDestination::Playlists,
            MusicDestination::PublicPlaylists,
            MusicDestination::Live,
            MusicDestination::Inbox,
        ] {
            let row = SidebarDestination::for_music(destination);
            assert_eq!(row.music_destination(), Some(destination));
        }
        assert_eq!(SidebarDestination::Show.music_destination(), None);
        assert_eq!(SidebarDestination::Settings.music_destination(), None);
    }

    /// ADR 0089 Decision 1: the shell form at each side of the breakpoint.
    #[test]
    fn shell_form_gives_tab_bar_below_the_breakpoint_and_sidebar_at_or_above_it() {
        let breakpoint = 940.0;
        assert_eq!(shell_form(939.0, breakpoint), ShellForm::TabBar);
        assert_eq!(shell_form(939.9, breakpoint), ShellForm::TabBar);
        assert_eq!(shell_form(940.0, breakpoint), ShellForm::Sidebar);
        assert_eq!(shell_form(940.1, breakpoint), ShellForm::Sidebar);
        assert_eq!(shell_form(1120.0, breakpoint), ShellForm::Sidebar);
    }

    /// ADR 0089 Decision 1: the tab bar holds Search, Releases, Show and
    /// Inbox, and More holds the other rows. The union is every sidebar row.
    #[test]
    fn tab_bar_tabs_and_more_menu_hold_each_sidebar_row_once() {
        let sidebar = SidebarVm::new(SidebarCounts::default(), None);
        let vm = TabBarVm::new(&sidebar);
        let tabs: Vec<_> = vm.items().iter().map(|item| item.destination).collect();
        assert_eq!(
            tabs,
            [
                SidebarDestination::Search,
                SidebarDestination::Releases,
                SidebarDestination::Show,
                SidebarDestination::Inbox,
            ]
        );
        let more: Vec<_> = vm.more_rows().iter().map(|row| row.label).collect();
        assert_eq!(
            more,
            [
                "Artists",
                "My playlists",
                "Public playlists",
                "Live",
                "Settings",
            ]
        );
        let mut union: Vec<_> = vm
            .items()
            .iter()
            .map(|item| item.destination)
            .chain(vm.more_rows().iter().map(|row| row.destination))
            .collect();
        let mut sidebar_rows: Vec<_> = sidebar.rows().map(|row| row.destination).collect();
        union.sort_by_key(|destination| *destination as u8);
        sidebar_rows.sort_by_key(|destination| *destination as u8);
        assert_eq!(union, sidebar_rows);
    }

    /// ADR 0089 Decision 1: a tab follows the selected destination, and More
    /// is selected for a menu destination.
    #[test]
    fn tab_bar_selection_follows_the_destination_and_more_takes_menu_rows() {
        let tab = TabBarVm::new(&SidebarVm::new(
            SidebarCounts::default(),
            Some(SidebarDestination::Show),
        ));
        let selected: Vec<_> = tab
            .items()
            .iter()
            .filter(|item| item.selected)
            .map(|item| item.destination)
            .collect();
        assert_eq!(selected, [SidebarDestination::Show]);
        assert!(!tab.more_selected());

        let menu = TabBarVm::new(&SidebarVm::new(
            SidebarCounts::default(),
            Some(SidebarDestination::Live),
        ));
        assert!(menu.more_selected());
        assert!(menu.items().iter().all(|item| !item.selected));
        let marked: Vec<_> = menu
            .more_rows()
            .iter()
            .filter(|row| row.selected)
            .map(|row| row.destination)
            .collect();
        assert_eq!(marked, [SidebarDestination::Live]);
    }

    /// ADR 0089 Decision 1: the Inbox tab shows its count, and its
    /// accessibility label names the count in words.
    #[test]
    fn tab_bar_inbox_tab_shows_its_count() {
        let vm = TabBarVm::new(&SidebarVm::new(
            SidebarCounts {
                inbox: 3,
                playlists: 0,
            },
            None,
        ));
        let inbox = vm
            .items()
            .iter()
            .find(|item| item.destination == SidebarDestination::Inbox)
            .expect("Inbox tab");
        assert_eq!(inbox.label, "Inbox 3");
        assert_eq!(inbox.a11y_label, "Inbox, 3 items need a decision");
    }
}

//! The release sections of an artist page (ADR 0085 Decision 3, ADR 0084
//! Decision 7, packet 017).
//!
//! The feed page and the name level page show their releases through this
//! one composite. It draws each section heading, the section note, the
//! status of the `MusicIndex` part, and each release row. The view model
//! decides each text, each mark and each open action. This composite only
//! lays them out with named tokens.

#![warn(clippy::pedantic)]

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    div, AnyElement, App, ClickEvent, Image, IntoElement, Modifiers, ParentElement, ScrollHandle,
    SharedString, Styled, Window,
};

use crate::localization::message;
use crate::ui::composites::music_column_scroll::ScrollReveal;
use crate::ui::composites::release_download_state::render_release_library_control;
use crate::ui::composites::release_row_menu::{release_row_menu, ReleaseRowMenuContext};
use crate::ui::composites::release_section_controls::{
    render_release_tiles, render_section_heading_with_controls,
};
use crate::ui::composites::{
    EntityKind, ListRow, ListRowA11yLabel, TagBadge, TagBadgeDisplay, Thumbnail, ThumbnailSize,
};
use crate::ui::primitives::{Checkbox, CheckboxState, Label, LabelVariant, SectionHeader};
use crate::ui::tokens::{color, Radius, SemanticColor, Spacing};
use crate::view_models::list_page::ListView;
use crate::view_models::list_selection::RowCheckState;
use crate::view_models::name_level_page::ReleaseListStatus;
use crate::view_models::publisher_page::{
    PublisherPageAlbumVm, PublisherPageSectionVm, TitleDisplay,
};
use crate::view_models::release_page::PodrollSectionVm;
use crate::view_models::release_section_order::{ReleaseSectionCommand, ReleaseSectionId};
use crate::view_models::workspace::ReleaseKey;

/// A click on a release row (ADR 0085 Decision 7 design, ADR 0084 packet
/// 018). `label` is the display title of the release. The app layer opens
/// the release page, or changes the selection in selection mode. The
/// composite builds no navigation of its own.
pub(crate) type ClickReleaseCallback =
    Rc<dyn Fn(&ReleaseKey, String, Modifiers, &mut Window, &mut App)>;

/// A click on the checkbox of a release row (ADR 0084 packet 018).
pub(crate) type ToggleReleaseCallback = Rc<dyn Fn(&ReleaseKey, &mut Window, &mut App)>;

/// A click on a playlist row of a publisher page (musicindex ADR 0081
/// R-CURATOR-3). The argument is the feed GUID of the playlist. The app
/// layer opens the playlist page.
pub(crate) type OpenPlaylistCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A click on a podroll row opens the recommended release page.
pub(crate) type OpenPodrollCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A command of a section heading, with the id of its section (musicindex
/// ADR 0053 R-LIST-9). The app layer sets the state of the section and
/// builds the page again in place.
pub(crate) type SectionCommandCallback =
    Rc<dyn Fn(&ReleaseSectionId, ReleaseSectionCommand, &mut Window, &mut App)>;

/// The release rows of a page in the Music detail column, with their
/// selection facts (ADR 0084 Decision 10, packet 018). The app layer sets
/// `PublisherPageAlbumVm::selection` on each row of `sections`.
pub(crate) struct ReleaseSectionRows {
    /// The sections of the page, in their visible order.
    pub(crate) sections: Vec<PublisherPageSectionVm>,
    /// The held scroll handle of the detail column.
    pub(crate) scroll: ScrollHandle,
    /// The request to keep the focused row in view.
    pub(crate) reveal: ScrollReveal,
    /// A click on the body of a release row.
    pub(crate) on_click_release: ClickReleaseCallback,
    /// A click on the checkbox of a release row.
    pub(crate) on_toggle_release: ToggleReleaseCallback,
    /// A click on a playlist row (musicindex ADR 0081 R-CURATOR-3).
    pub(crate) on_open_playlist: OpenPlaylistCallback,
    /// The context of the release row menus (ADR 0084 task 031). The app
    /// layer sets `PublisherPageAlbumVm::menu` on each row.
    pub(crate) menu: ReleaseRowMenuContext,
    /// A command of a section heading (musicindex ADR 0053 R-LIST-9).
    pub(crate) on_section_command: SectionCommandCallback,
    /// The list bar above the first section (ADR 0090 task 004). `None`
    /// when the page has no selectable release. The page shell takes it.
    pub(crate) list_bar: Option<AnyElement>,
    /// The pinned copy of the list bar, once the bar has scrolled above the
    /// viewport (ADR 0090 Decision 5). The page shell takes it.
    pub(crate) pinned_list_bar: Option<AnyElement>,
}

/// One section, with its heading, its note, its status and its release
/// rows (ADR 0085 Decision 3, ADR 0084 Decision 7).
#[must_use]
pub(crate) fn render_release_section(
    section: &PublisherPageSectionVm,
    album_thumbs: &BTreeMap<String, Option<Arc<Image>>>,
    rows: &ReleaseSectionRows,
    cx: &App,
) -> AnyElement {
    let heading = match section.controls.clone() {
        Some(controls) => render_section_heading_with_controls(
            &section.heading,
            controls,
            &rows.on_section_command,
            cx,
        ),
        None => SectionHeader::new(section.heading.clone()).into_any_element(),
    };
    let mut body = div()
        .flex()
        .flex_col()
        .gap(Spacing::XS.scaled(cx))
        .child(heading);
    if let Some(note) = section.note {
        body = body.child(
            Label::new(note)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::SecondaryLabel),
        );
    }
    if let Some(status) = &section.status {
        body = body.child(render_release_list_status(status, cx));
    }
    // Musicindex ADR 0053 R-LIST-9: the Tiles view draws the same rows as
    // tiles, in the same order.
    let entries = if section.view == ListView::Tiles {
        render_release_tiles(&section.rows, &section.heading, album_thumbs, rows, cx)
    } else {
        div()
            .flex()
            .flex_col()
            .gap(Spacing::XXS.scaled(cx))
            .children(
                section
                    .rows
                    .iter()
                    .map(|row| render_release_row(row, &section.heading, album_thumbs, rows, cx)),
            )
            .into_any_element()
    };
    body.child(entries).into_any_element()
}

/// Renders the podroll with the same image and text layout as a release row.
pub(crate) fn render_podroll_section(
    section: &PodrollSectionVm,
    thumbnails: &BTreeMap<String, Option<Arc<Image>>>,
    on_open: &OpenPodrollCallback,
    cx: &App,
) -> AnyElement {
    let rows = section.rows.iter().map(|row| {
        let image = row
            .image_url
            .as_deref()
            .and_then(|url| thumbnails.get(url))
            .and_then(Clone::clone);
        let mut text = div()
            .flex()
            .flex_col()
            .min_w_0()
            .overflow_hidden()
            .gap(Spacing::XXS.scaled(cx))
            .child(Label::new(row.title.clone()).variant(LabelVariant::Headline));
        if let Some(artist) = &row.artist {
            text = text.child(Label::new(artist.clone()).variant(LabelVariant::Caption));
        }
        let row_id = row.open_feed_guid.as_deref().map_or_else(
            || format!("podroll:inert:{}", row.title),
            |guid| format!("podroll:{guid}"),
        );
        let mut list_row = ListRow::new(SharedString::from(row_id))
            .child(Thumbnail::new(EntityKind::Release, ThumbnailSize::Sm).image(image))
            .child(div().flex_1().min_w_0().child(text));
        if let Some(guid) = row.open_feed_guid.as_deref() {
            let on_open = Rc::clone(on_open);
            let guid = guid.to_owned();
            list_row = list_row
                .a11y_label(ListRowA11yLabel {
                    label: SharedString::from(message(
                        "library-release-section-open-accessible",
                        &[("title", row.title.as_str().into())],
                    )),
                })
                .on_click(move |_event, window, cx| on_open(&guid, window, cx));
        }
        list_row.into_any_element()
    });
    div()
        .flex()
        .flex_col()
        .gap(Spacing::XS.scaled(cx))
        .child(SectionHeader::new(section.heading))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(Spacing::XXS.scaled(cx))
                .children(rows),
        )
        .into_any_element()
}

/// The status of the `MusicIndex` part of a release list. A failure shows
/// its report first, and its technical detail after it.
#[must_use]
pub(crate) fn render_release_list_status(status: &ReleaseListStatus, cx: &App) -> AnyElement {
    match status {
        ReleaseListStatus::Loading(text) | ReleaseListStatus::MoreAvailable(text) => {
            Label::new(*text)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::TertiaryLabel)
                .into_any_element()
        }
        ReleaseListStatus::Failed { report, detail } => div()
            .flex()
            .flex_col()
            .gap(Spacing::XXS.scaled(cx))
            .p(Spacing::SM.scaled(cx))
            .rounded(Radius::MD.scaled(cx))
            .border_1()
            .border_color(color(cx, SemanticColor::Separator))
            .child(
                Label::new(*report)
                    .variant(LabelVariant::Body)
                    .color(SemanticColor::WarningLabel),
            )
            .child(
                Label::new(detail.clone())
                    .variant(LabelVariant::Caption)
                    .color(SemanticColor::TertiaryLabel),
            )
            .into_any_element(),
    }
}

fn render_release_row(
    row: &PublisherPageAlbumVm,
    section_heading: &str,
    album_thumbs: &BTreeMap<String, Option<Arc<Image>>>,
    rows: &ReleaseSectionRows,
    cx: &App,
) -> AnyElement {
    let (title, missing_note) = title_display_text(&row.title);
    let row_id = row
        .feed_guid
        .clone()
        .unwrap_or_else(|| format!("no-guid:{title}"));
    let thumb_image = row
        .image_url
        .as_deref()
        .and_then(|url| album_thumbs.get(url))
        .and_then(Clone::clone);

    // Column text does not call `truncate()` (ADR 0063,
    // docs/troubleshooting/column-text-truncation.md). `overflow_hidden()`
    // is the required mitigation for text stacked in a flex column.
    let mut text_block = div()
        .flex()
        .flex_col()
        .min_w_0()
        .overflow_hidden()
        .gap(Spacing::XXS.scaled(cx))
        .child(
            div().flex().min_w_0().child(
                div().flex_1().min_w_0().child(
                    Label::new(title.clone())
                        .variant(LabelVariant::Headline)
                        .truncated(),
                ),
            ),
        );
    if let Some(missing_note) = missing_note {
        text_block = text_block.child(
            Label::new(missing_note)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::TertiaryLabel),
        );
    }
    if let Some(artist) = &row.artist {
        text_block = text_block.child(
            div().flex().min_w_0().child(
                div().flex_1().min_w_0().child(
                    Label::new(artist.display_text())
                        .variant(LabelVariant::Caption)
                        .truncated(),
                ),
            ),
        );
    }
    // ADR 0126 Decision 11.3: a one-side or conflict row names who stated
    // which role. ADR 0084 Decision 7: a "Matched by name" row tells that
    // the relation is inferred. A row in each other section shows no
    // detail line: its section already tells the relation.
    if let Some(detail_line) = &row.detail_line {
        text_block = text_block.child(
            Label::new(detail_line.clone())
                .variant(LabelVariant::Micro)
                .color(SemanticColor::WarningLabel),
        );
    }

    // ADR 0084 packet 018: the selection facts of the row come from the
    // view model. The checkbox shows only in selection mode.
    let selection = &row.selection;
    let mut list_row = ListRow::new(SharedString::from(row.element_id(section_heading)))
        .selected(selection.is_marked())
        .focused(selection.focused)
        .scroll_probe(selection.focused.then(|| rows.reveal.probe()));
    if let (true, Some(open)) = (selection.checkbox_visible, &row.open) {
        let on_toggle_release = Rc::clone(&rows.on_toggle_release);
        let key = open.key.clone();
        list_row = list_row.checkbox(
            Checkbox::new(
                SharedString::from(format!("publisher-album-checkbox:{row_id}")),
                checkbox_state_for(selection.check_state),
            )
            .a11y_label(selection.checkbox_a11y_label.clone())
            .on_click(move |_event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                on_toggle_release(&key, window, cx);
            })
            .into_any_element(),
        );
    }
    // Musicindex ADR 0081 R-CURATOR-3: a playlist row has the playlist
    // thumbnail.
    let thumb_kind = if row.playlist_open.is_some() {
        EntityKind::Playlist
    } else {
        EntityKind::Release
    };
    list_row = list_row
        .child(Thumbnail::new(thumb_kind, ThumbnailSize::Sm).image(thumb_image))
        .child(div().flex_1().min_w_0().child(text_block));

    list_row = with_open_click(list_row, row, &title, rows);

    // ADR 0101 Decision 6, amended 2026-10-22; ADR 0084 task 033: the
    // download-state icon replaces the "In Library" mark of decision
    // D13. "Not listed by this feed" is a different fact (R3-09) and
    // keeps its own badge.
    if row.not_listed {
        list_row = list_row.child(TagBadge::new(TagBadgeDisplay {
            kind: EntityKind::Generic,
            label: Some(SharedString::from(PublisherPageAlbumVm::NOT_LISTED_LABEL)),
        }));
    }
    // A playlist row has no download state.
    if let Some(target) = row.library_icon_target() {
        list_row = list_row.trailing(render_release_library_control(
            &row.download_state,
            format!("{row_id}-download-state"),
            &target,
            row.menu.as_ref(),
            &rows.menu,
        ));
    }

    // ADR 0084 task 031: the one release row menu, the same as a row of
    // the Releases list. The view model gives `None` in selection mode.
    list_row
        .menu_cell(release_row_menu(row.menu.as_ref(), &rows.menu))
        .into_any_element()
}

/// The click of a release row or of a playlist row. The view model decides
/// the open action's availability. A row with no open action gets no click
/// handler, so it stays inert.
fn with_open_click(
    mut list_row: ListRow,
    row: &PublisherPageAlbumVm,
    title: &str,
    rows: &ReleaseSectionRows,
) -> ListRow {
    if let Some(open) = &row.open {
        let on_click_release = Rc::clone(&rows.on_click_release);
        let key = open.key.clone();
        let label = title.to_owned();
        list_row = list_row
            .a11y_label(ListRowA11yLabel {
                label: open.a11y_label.clone().into(),
            })
            .on_click(move |event: &ClickEvent, window, cx| {
                on_click_release(&key, label.clone(), event.modifiers(), window, cx);
            });
    }
    // Musicindex ADR 0081 R-CURATOR-3: a click on a playlist row opens the
    // playlist page.
    if let Some(open) = &row.playlist_open {
        let on_open_playlist = Rc::clone(&rows.on_open_playlist);
        let feed_guid = open.feed_guid.clone();
        list_row = list_row
            .a11y_label(ListRowA11yLabel {
                label: open.a11y_label.clone().into(),
            })
            .on_click(move |_event: &ClickEvent, window, cx| {
                on_open_playlist(&feed_guid, window, cx);
            });
    }
    list_row
}

/// Maps the typed check state of the view model to the state of the
/// checkbox primitive. A release row has one member, so it never reads
/// mixed. The singles group page uses it for its `MusicIndex` rows.
#[must_use]
pub(crate) fn checkbox_state_for(check_state: RowCheckState) -> CheckboxState {
    match check_state {
        RowCheckState::Checked => CheckboxState::Checked,
        RowCheckState::Mixed => CheckboxState::Mixed,
        RowCheckState::Clear => CheckboxState::NotChecked,
    }
}

/// The visible title of a row, and the "No title" note when the release
/// states no title.
#[must_use]
pub(crate) fn title_display_text(title: &TitleDisplay) -> (String, Option<&'static str>) {
    match title {
        TitleDisplay::Stated(text) => (text.clone(), None),
        TitleDisplay::Missing(guid) => (guid.clone(), Some(TitleDisplay::MISSING_LABEL)),
    }
}

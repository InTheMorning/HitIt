//! Feed page screen (ADR 0077 packet 004, ADR 0082 packet 002, ADR 0085
//! Decisions 2 to 4 and 6 to 7).
//!
//! This screen composes [`PublisherPageVm`]. It decides no section, no
//! level text and no action availability: the view model decides each
//! one. `PublisherPageContext` (Library or Index) tells the screen which
//! loading message to show and whether to show the "other releases"
//! failure notice; the sections come from the view model alone, the same
//! for each context (ADR 0084 Decision 4). The release sections draw
//! through the shared composite `release_section_list`, which the name
//! level page also uses (ADR 0084 packet 017).

#![warn(clippy::pedantic)]

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    div, prelude::*, AnyElement, App, Image, IntoElement, ParentElement, SharedString, Styled,
    Window,
};

use crate::media::header_glow::GlowImage;
use crate::ui::composites::music_column_scroll::music_column_tracked_scrollbar;
use crate::ui::composites::page_scroll_content::page_scroll_content;
use crate::ui::composites::release_section_list::{
    render_podroll_section, render_release_section, title_display_text, OpenPodrollCallback,
    ReleaseSectionRows,
};
use crate::ui::composites::{
    identity_action_button, musicindex_link, CollectionArt, CollectionArtImage, CoverBackdrop,
    DetailHeader, DetailHeaderDataRow, DetailHeaderDisplay, EntityKind,
    IdentityActionButtonDisplay, IdentityActionKind, ListRow, ListRowA11yLabel,
    MusicIndexLinkDisplay, PageTitleKind, ThumbnailSize,
};
use crate::ui::primitives::{Label, LabelVariant, SectionHeader};
use crate::ui::tokens::{color, Radius, SemanticColor, Spacing};
use crate::view_models::collection_art::CollectionKind;
use crate::view_models::entity_detail::musicindex_not_in_index_label;
use crate::view_models::publisher_page::{
    CoCreditedFeedVm, OtherAlbumsStatus, PublisherPageContext, PublisherPageLoadDisplay,
    PublisherPageVm,
};

/// Opens the feed page of a feed GUID (ADR 0082 Decision 5). The app layer
/// supplies one; the screen builds no navigation of its own.
type OpenPublisherCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Renders a feed page from `PublisherPageVm`.
///
/// `album_thumbs` holds each album artwork image the app layer already
/// resolved, keyed by its `image_url` (ADR 0077 packet 004, orchestrator
/// fix 5). `header_art` is the loaded header art of the page: the feed's
/// own channel image or the logo mosaic of its albums (ADR 0084 Decision
/// 12). `header_glow` is the prepared glow behind the header, or `None`
/// while it is not ready (ADR 0101 Decision 4, task 002). The screen
/// fetches no image of its own.
///
/// `on_open_publisher` opens the feed page of a shared releases
/// entry's feed GUID (ADR 0082 Decision 5). `rows` gives the release rows
/// with their selection facts and their clicks (Required Change 7, ADR
/// 0084 packet 018). The app layer supplies each callback; the screen
/// builds no navigation of its own.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "the page renderer takes each already-resolved value of its host"
)]
pub(crate) fn render_publisher_page(
    vm: &PublisherPageVm,
    context: PublisherPageContext,
    album_thumbs: &BTreeMap<String, Option<Arc<Image>>>,
    header_art: CollectionArtImage,
    header_glow: Option<Arc<GlowImage>>,
    on_open_publisher: impl Fn(&str, &mut Window, &mut App) + 'static,
    on_open_podroll: impl Fn(&str, &mut Window, &mut App) + 'static,
    mut rows: ReleaseSectionRows,
    cx: &App,
) -> AnyElement {
    let on_open_publisher: OpenPublisherCallback = Rc::new(on_open_publisher);
    let on_open_podroll: OpenPodrollCallback = Rc::new(on_open_podroll);
    // ADR 0090 task 004: the list bar sits after the header and the notice,
    // and before the first section. Its pinned copy overlays the rows.
    let list_bar = rows.list_bar.take();
    let pinned_list_bar = rows.pinned_list_bar.take();
    let container = div()
        .id("publisher-page")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .p(Spacing::LG.scaled(cx))
        .child(
            page_scroll_content(cx)
                .gap(Spacing::LG.scaled(cx))
                .child(render_header(vm, header_art, header_glow))
                .child(render_sections(
                    vm,
                    context,
                    album_thumbs,
                    list_bar,
                    &rows,
                    cx,
                ))
                .when_some(
                    render_shares_albums_with(vm, &on_open_publisher, cx),
                    ParentElement::child,
                )
                .when_some(
                    vm.podroll().map(|section| {
                        render_podroll_section(&section, album_thumbs, &on_open_podroll, cx)
                    }),
                    ParentElement::child,
                ),
        );
    // ADR 0084 packet 018: the page holds the scroll handle of the detail
    // column, so a key can keep the focused row in view.
    music_column_tracked_scrollbar(container, &rows.scroll, pinned_list_bar)
}

fn render_header(
    vm: &PublisherPageVm,
    header_art: CollectionArtImage,
    header_glow: Option<Arc<GlowImage>>,
) -> AnyElement {
    let badge = vm.header_badge();
    let data_rows = vm
        .header_facts()
        .into_iter()
        .map(|fact| DetailHeaderDataRow {
            label: fact.label.into(),
            value: fact.value.into(),
            max_lines: 3,
        })
        .collect();
    let header_actions = vm
        .header_actions()
        .into_iter()
        .map(|action| match action {
            crate::view_models::publisher_page::PublisherPageHeaderAction::Funding {
                url,
                label,
                tooltip,
                a11y_label,
            } => identity_action_button(IdentityActionButtonDisplay {
                id: format!("publisher-funding:{url}").into(),
                kind: IdentityActionKind::Funding,
                a11y_label: a11y_label.into(),
                label: Some(label.into()),
                tooltip: Some(tooltip.into()),
            })
            .on_click(move |_, _, _| {
                let _ = open::that(&url);
            })
            .into_any_element(),
            crate::view_models::publisher_page::PublisherPageHeaderAction::MusicIndex(url) => {
                musicindex_link(MusicIndexLinkDisplay {
                    id: "publisher-open-musicindex".into(),
                    url: url.map(SharedString::from),
                    unavailable_text: musicindex_not_in_index_label(),
                })
            }
        })
        .collect();
    let header = DetailHeader::new(DetailHeaderDisplay {
        kind: EntityKind::from_header_role(badge.role),
        hollow: !badge.confirmed,
        label: Some(badge.word.clone().into()),
        title: vm.title_text().into(),
        subtitle: None,
        data_rows,
    })
    .name_links(header_actions)
    .art(CollectionArt::new(
        header_art,
        CollectionKind::Artist,
        ThumbnailSize::XXl,
    ))
    // musicindex ADR 0068 R-TYPE-2: the feed page is the page of a label or
    // another publisher, so it uses the label title size.
    .title_size(PageTitleKind::Label.size())
    .into_any_element();
    CoverBackdrop::new(header_glow, header).into_any_element()
}

fn render_sections(
    vm: &PublisherPageVm,
    context: PublisherPageContext,
    album_thumbs: &BTreeMap<String, Option<Arc<Image>>>,
    list_bar: Option<AnyElement>,
    rows: &ReleaseSectionRows,
    cx: &App,
) -> AnyElement {
    let mut body = div().flex().flex_col().gap(Spacing::LG.scaled(cx));

    if matches!(context, PublisherPageContext::Library) {
        if let OtherAlbumsStatus::Unavailable { report, detail } = vm.other_albums_status() {
            body = body.child(unavailable_notice(report, &detail, cx));
        }
    }
    body = body.children(list_bar);
    for section in &rows.sections {
        body = body.child(render_release_section(section, album_thumbs, rows, cx));
    }

    body.into_any_element()
}

/// The report of a failed request for the releases that are not in the
/// Library, with its technical detail shown after it (R3-02a).
fn unavailable_notice(report: &'static str, detail: &str, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(Spacing::XXS.scaled(cx))
        .p(Spacing::SM.scaled(cx))
        .rounded(Radius::MD.scaled(cx))
        .border_1()
        .border_color(color(cx, SemanticColor::Separator))
        .child(
            Label::new(report)
                .variant(LabelVariant::Body)
                .color(SemanticColor::WarningLabel),
        )
        .child(
            Label::new(detail.to_owned())
                .variant(LabelVariant::Caption)
                .color(SemanticColor::TertiaryLabel),
        )
        .into_any_element()
}

/// The shared releases section (ADR 0082 Decision 5): one row for each
/// entry, with its title, its count and its roles. The heading and the
/// note come from the view model (musicindex ADR 0085 R-WORD-10). A click
/// opens the entry's feed page through `on_open_publisher`. `None` when
/// the page has no entry: the section is then absent.
fn render_shares_albums_with(
    vm: &PublisherPageVm,
    on_open_publisher: &OpenPublisherCallback,
    cx: &App,
) -> Option<AnyElement> {
    let entries: Vec<CoCreditedFeedVm> = vm.shares_albums_with();
    if entries.is_empty() {
        return None;
    }
    let rows = entries
        .into_iter()
        .map(|entry| {
            let on_open_publisher = Rc::clone(on_open_publisher);
            let guid = entry.publisher_feed_guid.clone();
            let (title, missing_note) = title_display_text(&entry.title);
            let row_id = SharedString::from(format!("shares-albums-with:{guid}"));
            let mut text_block = div()
                .flex()
                .flex_col()
                .min_w_0()
                .overflow_hidden()
                .gap(Spacing::XXS.scaled(cx))
                .child(
                    div().flex().min_w_0().child(
                        div().flex_1().min_w_0().child(
                            Label::new(title)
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
            text_block = text_block
                .child(Label::new(entry.count_and_roles_text()).variant(LabelVariant::Caption));
            ListRow::new(row_id)
                .a11y_label(ListRowA11yLabel {
                    label: entry.a11y_label.clone().into(),
                })
                .on_click(move |_event, window, cx| on_open_publisher(&guid, window, cx))
                .child(div().flex_1().min_w_0().child(text_block))
                .into_any_element()
        })
        .collect::<Vec<_>>();
    Some(
        div()
            .flex()
            .flex_col()
            .gap(Spacing::SM.scaled(cx))
            .child(SectionHeader::new(vm.shared_releases_heading()))
            .child(
                Label::new(PublisherPageVm::shared_releases_note())
                    .variant(LabelVariant::Caption)
                    .color(SemanticColor::SecondaryLabel),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(Spacing::XXS.scaled(cx))
                    .children(rows),
            )
            .into_any_element(),
    )
}

/// Renders the feed page's loading lifecycle (ADR 0077 packet 004). The
/// app layer selects `display`; this function only lays out its text. A
/// `Failed` display shows its report first, and its detail after it,
/// apart from the report (R3-02a).
#[must_use]
pub(crate) fn render_publisher_page_status(
    display: &PublisherPageLoadDisplay,
    cx: &App,
) -> AnyElement {
    match display {
        PublisherPageLoadDisplay::Loading { message }
        | PublisherPageLoadDisplay::Empty { message } => status_message(message.clone(), cx),
        PublisherPageLoadDisplay::Failed { report, detail } => div()
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(Spacing::XS.scaled(cx))
            .p(Spacing::LG.scaled(cx))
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

fn status_message(message: String, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .p(Spacing::LG.scaled(cx))
        .text_color(color(cx, SemanticColor::TertiaryLabel))
        .child(message)
        .into_any_element()
}

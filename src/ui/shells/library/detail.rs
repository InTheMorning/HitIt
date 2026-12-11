//! Library detail-pane dispatcher.

#![warn(clippy::pedantic)]

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{div, prelude::*, AnyElement, Context, Entity, FocusHandle, Image, ScrollHandle};
use gpui_component::input::InputState;

use crate::db;
use crate::library::PlaylistActorState;
use crate::library::{LibraryApp, LibraryDetail};
use crate::media::header_glow::GlowImage;
use crate::ui::composites::music_column_scroll::ListBarPin;
use crate::ui::composites::music_column_scroll::ScrollReveal;
use crate::ui::composites::CollectionArtImage;
use crate::ui::shells::library::feed_detail::render_library_feed_detail;
use crate::ui::shells::library::playlist_detail::{
    render_library_playlist_detail, LibraryPlaylistPage,
};
use crate::ui::shells::library::singles_group::render_library_singles_group_page;
use crate::ui::shells::library::track_detail::render_library_track_detail;
use crate::ui::shells::library::window_group::render_library_window_group_page;
use crate::view_models::detail_selection::ListBarVm;
use crate::view_models::library::{LibraryChromeDisplay, LibraryViewModel, MbTrackStatus};
use crate::view_models::list_page::ListPageKey;
use crate::view_models::list_selection::RowSelectionVm;
use crate::view_models::named_feeds::NamedFeed;

/// The selection facts and the scroll probe of one row of a Library
/// detail page (ADR 0084 Decision 10, packet 018). `LibraryApp` builds one
/// for each row of a release page, of a singles group page and of a
/// playlist page (packet 025), in the visible order.
pub(crate) struct DetailRowSlot {
    pub(crate) selection: RowSelectionVm,
    pub(crate) probe: Option<AnyElement>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "render_library_detail dispatches to all detail-pane variants; \
              the `playlist_actor` argument exists to avoid GPUI re-entrancy."
)]
pub(crate) fn render_library_detail(
    detail: &LibraryDetail,
    mb_status: &BTreeMap<i64, MbTrackStatus>,
    library_vm: &LibraryViewModel,
    album_thumbs: &BTreeMap<String, Option<Arc<Image>>>,
    playlists: &[db::Playlist],
    chrome: &LibraryChromeDisplay,
    rename_playlist_input: Entity<InputState>,
    renaming_playlist_id: Option<i64>,
    playlist_actor: Option<&PlaylistActorState>,
    playlist_rss_check: Option<&crate::runtime::PlaylistRssCheckSnapshot>,
    track_named_feeds: &[NamedFeed],
    hero_image: Option<Arc<Image>>,
    header_glow: Option<Arc<GlowImage>>,
    header_art: Option<CollectionArtImage>,
    list_bar: Option<ListBarVm>,
    list_bar_pin: &ListBarPin,
    row_slots: Vec<DetailRowSlot>,
    row_reveal: &ScrollReveal,
    scroll: &ScrollHandle,
    detail_focus: &FocusHandle,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    match detail {
        // ADR 0084 Decision 3: `LibraryApp::render_detail_column` renders an
        // open Discover view before it reaches this dispatcher. If a later
        // path reaches this arm, it shows no content. The render path never
        // panics.
        LibraryDetail::None => div().size_full().into_any_element(),

        LibraryDetail::Album(album) => render_library_feed_detail(
            album,
            mb_status,
            library_vm,
            album_thumbs,
            hero_image,
            header_glow,
            list_bar,
            list_bar_pin,
            playlists,
            row_slots,
            row_reveal,
            scroll,
            detail_focus,
            cx,
        ),

        LibraryDetail::Track(frame) => {
            // The orchestrator correction of 2026-10-20: the view model
            // tells if a download of the release of the track is active.
            let release_download_active = library_vm.track_release_download_active(frame.track.id);
            render_library_track_detail(
                frame,
                playlists,
                chrome,
                track_named_feeds,
                release_download_active,
                hero_image,
                header_glow,
                scroll,
                cx,
            )
        }

        // ADR 0084 Decision 6: the group page reads the current tree at
        // each render, so a download or a removal updates it in place.
        LibraryDetail::SinglesGroup(key) => render_library_singles_group_page(
            library_vm.singles_group_page(key),
            header_art,
            list_bar,
            list_bar_pin,
            mb_status,
            playlists,
            album_thumbs,
            row_slots,
            library_vm.list_view(ListPageKey::SinglesGroup),
            scroll,
            detail_focus,
            cx,
        ),

        // ADR 0086 Decision 4: the window group page reads the cached
        // layout at each render, so a download or a removal updates it in
        // place.
        LibraryDetail::WindowGroup(key) => render_library_window_group_page(
            library_vm.window_group_page(key),
            header_art,
            list_bar,
            list_bar_pin,
            mb_status,
            playlists,
            album_thumbs,
            row_slots,
            library_vm.list_view(ListPageKey::WindowGroup),
            scroll,
            detail_focus,
            cx,
        ),

        LibraryDetail::Playlist(detail) => render_library_playlist_detail(
            LibraryPlaylistPage {
                detail,
                album_thumbs,
                header_art,
                chrome,
                rename_playlist_input,
                renaming_playlist_id,
                playlist_actor,
                playlist_rss_check,
                row_slots,
                scroll,
                playlists,
                track_works: library_vm.library_track_works(),
                detail_focus,
                show_cue_state: library_vm.show_cue_menu_state(),
            },
            cx,
        ),
    }
}

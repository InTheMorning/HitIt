shell-inbox-tracks-title = Tracks
shell-inbox-updates-title = Updates
shell-inbox-setup-title = Setup
shell-inbox-feed-updates-text =
    { $count ->
        [one] { $count } feed has updates from Music Index.
       *[other] { $count } feeds have updates from Music Index.
    }
shell-inbox-feed-updates-button = Apply updates
shell-inbox-feed-updates-accessible =
    { $count ->
        [one] Apply updates to { $count } feed
       *[other] Apply updates to { $count } feeds
    }
shell-inbox-tag-updates-text =
    { $count ->
        [one] { $count } file has tags that differ from the stored metadata.
       *[other] { $count } files have tags that differ from the stored metadata.
    }
shell-inbox-tag-updates-button =
    { $count ->
        [one] Update { $count } file
       *[other] Update { $count } files
    }
shell-inbox-tag-updates-accessible =
    { $count ->
        [one] Show the { $count } file whose tags differ from the stored metadata
       *[other] Show the { $count } files whose tags differ from the stored metadata
    }
shell-inbox-tag-report-button = Dismiss
shell-inbox-tag-report-accessible = Dismiss the tag update report

## Sidebar and tab bar

shell-tab-bar-more = More
# The count is the badge adjacent to the destination name.
shell-tab-bar-count = { $destination } { $count }
shell-sidebar-inbox-count =
    { $count ->
        [one] { shell-sidebar-inbox }, { $count } item needs a decision
       *[other] { shell-sidebar-inbox }, { $count } items need a decision
    }
shell-sidebar-playlist-count =
    { $count ->
        [one] { shell-sidebar-my-playlists }, { $count } playlist
       *[other] { shell-sidebar-my-playlists }, { $count } playlists
    }
shell-sidebar-search = Search
shell-sidebar-releases = Releases
shell-sidebar-artists = Artists
shell-sidebar-my-playlists = My playlists
shell-sidebar-public-playlists = Public playlists
shell-sidebar-live = Live
shell-sidebar-inbox = Inbox
shell-sidebar-show = Show
shell-sidebar-settings = Settings

## Toolbar

shell-toolbar-back = Back
shell-toolbar-forward = Forward
shell-toolbar-mark-accessible = Application mark
shell-toolbar-search-scope = Search Library and Index
shell-toolbar-search-submit = Search

## Menus and actions

shell-view-menu-rows = as Rows
shell-view-menu-tiles = as Tiles
shell-view-menu-sort = Sort By
shell-selection-copy = Copy
shell-selection-copy-accessible = Copy selected text
shell-frame-actions-accessible = Frame actions
shell-context-menu-trigger = Actions
shell-context-menu-empty = No actions
shell-button-unavailable-accessible = { $button }, unavailable
shell-app-menu-name = Application
shell-view-menu-name = View
shell-app-menu-services = Services
shell-app-menu-show-all = Show All
shell-app-menu-settings = Settings…
shell-app-menu-hide = Hide Application
shell-app-menu-hide-others = Hide Others
shell-app-menu-quit = Quit Application

## Keyboard shortcuts

shell-shortcut-open-row-menu = Open Row Menu
shell-shortcut-toggle-playback = Show Play/Pause
shell-shortcut-skip-playback-next = Next Show cue entry
shell-shortcut-skip-playback-previous = Previous Show cue entry
shell-shortcut-focus-search = Focus Search
shell-shortcut-find = Find
shell-shortcut-new-playlist = New Playlist
shell-shortcut-undo-removal = Undo Removal
shell-shortcut-select-music-tab = Music
shell-shortcut-select-show-tab = Show
shell-shortcut-select-settings-tab = Settings
shell-shortcut-refresh-library = Refresh Library
shell-shortcut-cancel-active-pane = Back
shell-shortcut-move-selection-up = Move Up
shell-shortcut-move-selection-down = Move Down
shell-shortcut-confirm-selection = Open
shell-shortcut-move-selection-page-up = Move Up a Page
shell-shortcut-move-selection-page-down = Move Down a Page
shell-shortcut-move-selection-home = Move to First Row
shell-shortcut-move-selection-end = Move to Last Row
shell-shortcut-toggle-focused-selection = Select Focused Row
shell-shortcut-select-all-visible = Select All Rows
shell-shortcut-open-focused-group = Open Group
shell-shortcut-close-focused-group = Close Group
shell-shortcut-move-row-up = Move Row Up
shell-shortcut-move-row-down = Move Row Down

## Page and frame titles

# The frames value is a list of the titles of hidden frames.
shell-workspace-collapsed = Off-screen: { $frames }
shell-workspace-frame-list-separator = { ", " }
shell-page-search-results = Search Results
shell-page-playlist = Playlist
shell-page-track = Track
shell-page-release = Release
shell-page-feed = Feed
shell-page-singles = Singles
# The ID is a stored playlist identifier.
shell-navigation-playlist-id = Playlist { $id }
# This page groups feeds and local music by artist name.
shell-navigation-artist-by-name = { $artist } · by name
shell-navigation-search-query = Search: { $query }
shell-page-artist-name = Artist name
shell-page-saved-search = Saved search
shell-frame-content = Content
shell-frame-detail = Detail
shell-frame-queue = Queue
shell-frame-close-accessible = Close frame
shell-workspace-frame-missing = workspace frame { $id } was not found

## Settings

# Keep flac and $PATH.
shell-settings-flac-placeholder = flac (from $PATH)
shell-settings-switch-tabs-error = Error switching tabs: { $cause }
shell-settings-open-page-error = Error opening page: { $cause }
shell-settings-playback-error = Playback error: { $cause }
shell-settings-error = Error: { $cause }
shell-settings-workspace-save-error = HitIt saved Settings but could not save the workspace. { $cause }
# The path includes the artists folder name.
shell-settings-saved = Saved settings. Music files download under { $path }
# The path includes the artists folder name.
shell-settings-download-path-error = App applied the saved settings but could not prepare { $path } for downloads: { $cause }

## Status bar

shell-status-undo-accessible = Undo. { $report }
shell-status-event-accessible = { $report } Recorded at { $time }, { $date }.
shell-status-feed-failures-accessible =
    { $count ->
        [one] { $count } feed failed in the latest feed check. Open the playlist
       *[other] { $count } feeds failed in the latest feed check. Open the playlist
    }
shell-status-feed-failures =
    { $count ->
        [one] { $count } feed failed
       *[other] { $count } feeds failed
    }
shell-status-reports-accessible =
    { $count ->
        [one] { $count } report. Open the notice with the repair actions
       *[other] { $count } reports. Open the notice with the repair actions
    }
shell-status-reports =
    { $count ->
        [one] { $count } report
       *[other] { $count } reports
    }
shell-status-show-accessible = Show: { $summary }. Open Show
shell-status-undo = Undo
shell-status-checking-feeds = Checking feeds
shell-status-checking-feeds-accessible = A feed check runs. Open the playlist
shell-status-show-active = Show active
shell-status-show-track = { $artist } - { $title }
shell-status-show-inactive = No active show

## Event reports

shell-event-studio-dismiss =
    { $count ->
        [one] Dismiss
       *[other] Dismiss reports
    }
shell-event-studio-dismiss-accessible =
    { $count ->
        [one] Dismiss the Studio report
       *[other] Dismiss the Studio reports
    }
# The time is the recorded date and time of the Studio report.
shell-event-studio-recorded = { $time } { $report }
shell-event-saved-search-deleted = Deleted the saved search "{ $name }".
shell-event-saved-search-restored = Put back the saved search "{ $name }".
shell-event-undo-playlist-changed = Undo changed nothing. The playlist "{ $name }" changed after the removal.
shell-event-undo-error = Undo changed nothing. { $cause }
shell-event-undo-searches-changed = Undo changed nothing. The saved searches changed after the deletion.
shell-event-removed-named-track-from-playlist = Removed "{ $track }" from "{ $playlist }".
shell-event-restored-named-track-from-playlist = Put back "{ $track }" in "{ $playlist }".
shell-event-removed-unnamed-track-from-playlist = Removed this track from "{ $playlist }".
shell-event-restored-unnamed-track-from-playlist = Put back this track in "{ $playlist }".
shell-event-removed-tracks-from-playlist =
    { $count ->
        [one] Removed { $count } track from "{ $playlist }".
       *[other] Removed { $count } tracks from "{ $playlist }".
    }
shell-event-restored-tracks-from-playlist =
    { $count ->
        [one] Put back { $count } track in "{ $playlist }".
       *[other] Put back { $count } tracks in "{ $playlist }".
    }
shell-event-removed-named-track-from-playlists =
    { $count ->
        [one] Removed "{ $track }" from { $count } playlist.
       *[other] Removed "{ $track }" from { $count } playlists.
    }
shell-event-restored-named-track-from-playlists =
    { $count ->
        [one] Put back "{ $track }" in { $count } playlist.
       *[other] Put back "{ $track }" in { $count } playlists.
    }
shell-event-removed-unnamed-track-from-playlists =
    { $count ->
        [one] Removed this track from { $count } playlist.
       *[other] Removed this track from { $count } playlists.
    }
shell-event-restored-unnamed-track-from-playlists =
    { $count ->
        [one] Put back this track in { $count } playlist.
       *[other] Put back this track in { $count } playlists.
    }

## Download reports

shell-progress-count = { $done } of { $total } done
# The until value is the time of the next try.
shell-download-waiting-title = Downloading { $position } of { $total }. Waiting for { $host } until { $until }
shell-download-running-title = Downloading { $position } of { $total }
# The time value is when the host sent HTTP 429.
shell-download-throttled = { $host } sent HTTP 429 (Too Many Requests) at { $time }. The app tries again at { $until }.
shell-download-waiting = The app waits for { $host } until { $until }.
shell-download-try = Try { $current } of { $total }.
# The cause is an error from the download service.
shell-download-error = The app could not download { $item }: { $cause }
shell-download-dismiss = Dismiss
shell-download-dismiss-accessible = Dismiss the download report
shell-download-stop-queued = Stop queued
shell-download-running-item-accessible = Downloading item { $position } of { $total }: { $item }.
shell-download-running-accessible = Downloading item { $position } of { $total }.
shell-download-failed-count = { $count } failed
shell-download-finished-title = Downloaded { $done } of { $total }. Finished { $time }
shell-download-finished-with-failures-title = Downloaded { $done } of { $total }, { $failed } failed. Finished { $time }
shell-download-finished-with-stops-title = Downloaded { $done } of { $total }, { $stopped } stopped. Finished { $time }
shell-download-finished-with-failures-and-stops-title = Downloaded { $done } of { $total }, { $failed } failed, { $stopped } stopped. Finished { $time }
shell-download-finished-accessible = Downloaded { $done } of { $total } items. Finished at { $time }.
shell-download-failed-accessible =
    { $count ->
        [one] { $count } download failed.
       *[other] { $count } downloads failed.
    }
shell-download-stopped-accessible =
    { $count ->
        [one] { $count } download stopped.
       *[other] { $count } downloads stopped.
    }
shell-download-stop-queued-accessible =
    { $count ->
        [one] Stop { $count } queued download
       *[other] Stop { $count } queued downloads
    }

## Form fields

shell-field-required-missing-accessible = { $field }, required. { $error }
shell-field-required-accessible = { $field }, required
shell-field-missing-accessible = { $field }. { $error }

## Letter bar

# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-releases-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show releases starting with { $letter }, selected
           *[no] Show releases starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show releases starting with a number or symbol, selected
           *[no] Show releases starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-artists-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show artists starting with { $letter }, selected
           *[no] Show artists starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show artists starting with a number or symbol, selected
           *[no] Show artists starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-playlists-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show playlists starting with { $letter }, selected
           *[no] Show playlists starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show playlists starting with a number or symbol, selected
           *[no] Show playlists starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-live-items-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show live items starting with { $letter }, selected
           *[no] Show live items starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show live items starting with a number or symbol, selected
           *[no] Show live items starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-results-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show results starting with { $letter }, selected
           *[no] Show results starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show results starting with a number or symbol, selected
           *[no] Show results starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-singles-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show singles starting with { $letter }, selected
           *[no] Show singles starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show singles starting with a number or symbol, selected
           *[no] Show singles starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-tracks-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show tracks starting with { $letter }, selected
           *[no] Show tracks starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show tracks starting with a number or symbol, selected
           *[no] Show tracks starting with a number or symbol
        }
    }
# The letter is a key from A to Z. The other key covers numbers and symbols.
shell-letter-bar-items-accessible =
    { $kind ->
        [letter] { $selected ->
            [yes] Show items starting with { $letter }, selected
           *[no] Show items starting with { $letter }
        }
       *[other] { $selected ->
            [yes] Show items starting with a number or symbol, selected
           *[no] Show items starting with a number or symbol
        }
    }

## Playlist options

shell-playlist-add-unnamed-accessible = Add to unnamed playlist
shell-playlist-add-named-accessible = Add to playlist { $playlist }

## Runtime

shell-runtime-hours-minutes = { $hours } h { $minutes } min
shell-runtime-minutes = { $minutes } min

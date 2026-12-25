## Library lists
library-list-title-results = Results
library-list-title-saved-search = Saved search
library-list-title-tracks = Tracks
library-list-title-items = Items
library-sort-relevance = Relevance
library-sort-newest = Newest
library-sort-oldest = Oldest
library-sort-a-to-z = A to Z
library-sort-z-to-a = Z to A
library-sort-track-order = Track Order
library-sort-track-order-reversed = Track Order, Reversed
library-sort-playlist-order = Playlist Order
library-sort-playlist-order-reversed = Playlist Order, Reversed
library-sort-curator-order = Curator Order
library-list-view-rows = Rows
library-list-view-tiles = Tiles
library-sort-reverse = Reverse

# The control also shows the sort name as its own label.
library-sort-reverse-accessible = Reverse, now { $sort }
library-list-scope-all = All
library-list-scope-library = In Library
library-list-scope-all-results-accessible = Show all results, Library and Music Index
library-list-scope-library-results-accessible = Show results in Library only
library-list-count-releases = { $count } releases
library-list-count-artists = { $count } artists
library-list-count-playlists = { $count } playlists
library-list-count-live-items = { $count } live items
library-list-count-results = { $count } results
library-list-count-singles = { $count } singles
library-list-count-tracks = { $count } tracks
library-list-count-items = { $count } items
library-list-scope-all-releases-accessible = Show all releases, Library and Music Index
library-list-scope-all-artists-accessible = Show all artists, Library and Music Index
library-list-scope-all-playlists-accessible = Show all playlists, Library and Music Index
library-list-scope-all-live-items-accessible = Show all live items, Library and Music Index
library-list-scope-all-singles-accessible = Show all singles, Library and Music Index
library-list-scope-all-tracks-accessible = Show all tracks, Library and Music Index
library-list-scope-all-items-accessible = Show all items, Library and Music Index
library-list-scope-library-releases-accessible = Show releases in Library only
library-list-scope-library-artists-accessible = Show artists in Library only
library-list-scope-library-playlists-accessible = Show playlists in Library only
library-list-scope-library-live-items-accessible = Show live items in Library only
library-list-scope-library-singles-accessible = Show singles in Library only
library-list-scope-library-tracks-accessible = Show tracks in Library only
library-list-scope-library-items-accessible = Show items in Library only
library-list-view-rows-releases-accessible = Show releases as rows
library-list-view-rows-artists-accessible = Show artists as rows
library-list-view-rows-playlists-accessible = Show playlists as rows
library-list-view-rows-live-items-accessible = Show live items as rows
library-list-view-rows-results-accessible = Show results as rows
library-list-view-rows-singles-accessible = Show singles as rows
library-list-view-rows-tracks-accessible = Show tracks as rows
library-list-view-rows-items-accessible = Show items as rows
library-list-view-tiles-releases-accessible = Show releases as tiles
library-list-view-tiles-artists-accessible = Show artists as tiles
library-list-view-tiles-playlists-accessible = Show playlists as tiles
library-list-view-tiles-live-items-accessible = Show live items as tiles
library-list-view-tiles-results-accessible = Show results as tiles
library-list-view-tiles-singles-accessible = Show singles as tiles
library-list-view-tiles-tracks-accessible = Show tracks as tiles
library-list-view-tiles-items-accessible = Show items as tiles

# The control also shows the sort name as its own label.
library-list-sort-releases-accessible =
    { $status ->
        [current] Sort releases by { $sort }, current sort
       *[available] Sort releases by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-artists-accessible =
    { $status ->
        [current] Sort artists by { $sort }, current sort
       *[available] Sort artists by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-playlists-accessible =
    { $status ->
        [current] Sort playlists by { $sort }, current sort
       *[available] Sort playlists by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-live-items-accessible =
    { $status ->
        [current] Sort live items by { $sort }, current sort
       *[available] Sort live items by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-results-accessible =
    { $status ->
        [current] Sort results by { $sort }, current sort
       *[available] Sort results by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-singles-accessible =
    { $status ->
        [current] Sort singles by { $sort }, current sort
       *[available] Sort singles by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-tracks-accessible =
    { $status ->
        [current] Sort tracks by { $sort }, current sort
       *[available] Sort tracks by { $sort }
    }

# The control also shows the sort name as its own label.
library-list-sort-items-accessible =
    { $status ->
        [current] Sort items by { $sort }, current sort
       *[available] Sort items by { $sort }
    }
library-selection-select-all-accessible = Select each item in this list
library-selection-select-all = Select all
library-selection-empty = Select items
library-selection-clear = Clear
library-selection-clear-accessible = Clear the selection
library-selection-move-top = Move to top
library-selection-move-bottom = Move to bottom
library-selection-playlist-remove = Remove { $count } from playlist
library-selection-playlist-remove-accessible =
    { $count ->
        [one] Remove { $count } track from playlist
       *[other] Remove { $count } tracks from playlist
    }
library-selection-playlist-add = Add { $count } to playlist
library-selection-playlist-move-top-accessible =
    { $count ->
        [one] Move { $count } track to top
       *[other] Move { $count } tracks to top
    }
library-selection-playlist-move-bottom-accessible =
    { $count ->
        [one] Move { $count } track to bottom
       *[other] Move { $count } tracks to bottom
    }
library-selection-playlist-remove-library-accessible =
    { $count ->
        [one] Remove { $count } track from Library…
       *[other] Remove { $count } tracks from Library…
    }
library-selection-playlist-remove-library = Remove from Library…
library-selection-download-item =
    { $count ->
        [one] Download { $count } item
       *[other] Download { $count } items
    }
library-selection-download-track =
    { $count ->
        [one] Download { $count } track
       *[other] Download { $count } tracks
    }
library-selection-download-release =
    { $count ->
        [one] Download { $count } release
       *[other] Download { $count } releases
    }
library-selection-download-single =
    { $count ->
        [one] Download { $count } single
       *[other] Download { $count } singles
    }
library-selection-add-item =
    { $count ->
        [one] Add { $count } item to playlist
       *[other] Add { $count } items to playlist
    }
library-selection-add-track =
    { $count ->
        [one] Add { $count } track to playlist
       *[other] Add { $count } tracks to playlist
    }
library-selection-add-release =
    { $count ->
        [one] Add { $count } release to playlist
       *[other] Add { $count } releases to playlist
    }
library-selection-add-single =
    { $count ->
        [one] Add { $count } single to playlist
       *[other] Add { $count } singles to playlist
    }
library-selection-remove-item =
    { $count ->
        [one] Remove { $count } item…
       *[other] Remove { $count } items…
    }
library-selection-remove-track =
    { $count ->
        [one] Remove { $count } track…
       *[other] Remove { $count } tracks…
    }
library-selection-remove-release =
    { $count ->
        [one] Remove { $count } release…
       *[other] Remove { $count } releases…
    }
library-selection-remove-single =
    { $count ->
        [one] Remove { $count } single…
       *[other] Remove { $count } singles…
    }
library-selection-selected-item =
    { $count ->
        [one] { $count } item selected
       *[other] { $count } items selected
    }
library-selection-selected-track =
    { $count ->
        [one] { $count } track selected
       *[other] { $count } tracks selected
    }
library-selection-selected-release =
    { $count ->
        [one] { $count } release selected
       *[other] { $count } releases selected
    }
library-selection-selected-single =
    { $count ->
        [one] { $count } single selected
       *[other] { $count } singles selected
    }
library-removal-track-title = Remove Track from Library?
library-removal-track-cancel-accessible = Cancel removing track from library
library-removal-track-confirm-accessible = Remove track from library
library-removal-album-title = Remove Album from Library?
library-removal-album-cancel-accessible = Cancel removing album from library
library-removal-album-confirm-accessible = Remove album from library
library-removal-cancel = Cancel
library-removal-confirm = Remove
library-removal-selection-cancel-accessible = Cancel removing the selection from the library
library-removal-selection-confirm-accessible = Remove the selection from the library
library-removal-track-no-references = This track is in no playlist. Removing it takes it out of the library.
library-removal-track-playlists =
    { $playlists ->
        [one] This track is in { $playlists } playlist. Removing it from the library will make it unavailable for playlist playback.
       *[other] This track is in { $playlists } playlists. Removing it from the library will make it unavailable for playlist playback.
    }
library-removal-track-cue =
    { $cue ->
        [one] The Show cue has { $cue } cue entry
       *[other] The Show cue has { $cue } cue entries
    } for this track. Removing it from the library makes it unavailable for playback.
library-removal-track-playlists-and-cue =
    { $playlists ->
        [one] This track is in { $playlists } playlist.
       *[other] This track is in { $playlists } playlists.
    } { $cue ->
        [one] The Show cue also has { $cue } cue entry
       *[other] The Show cue also has { $cue } cue entries
    } for this track. Removing it from the library will make it unavailable for playback.
library-removal-album-no-references = No track from this album is in a playlist. Removing the album takes its tracks out of the library.
library-removal-album-cue =
    { $cue ->
        [one] { $cue } track from this album is in the Show cue.
       *[other] { $cue } tracks from this album are in the Show cue.
    } Removing the album makes them unavailable for playback.
library-removal-album-playlists =
    { $playlists ->
        [one] { $playlists } track from this album is in playlists. Removing it from the library will make it unavailable for playlist playback.
       *[other] { $playlists } tracks from this album are in playlists. Removing them from the library will make them unavailable for playlist playback.
    }
library-removal-album-playlists-and-cue =
    { $playlists ->
        [one] { $playlists } track from this album is in playlists.
       *[other] { $playlists } tracks from this album are in playlists.
    } { $cue ->
        [one] { $cue } track from this album is in the Show cue.
       *[other] { $cue } tracks from this album are in the Show cue.
    } Removing the album makes them unavailable for playback.
library-removal-selection-title-item =
    { $count ->
        [one] Remove { $count } item from the Library?
       *[other] Remove { $count } items from the Library?
    }
library-removal-selection-title-track =
    { $count ->
        [one] Remove { $count } track from the Library?
       *[other] Remove { $count } tracks from the Library?
    }
library-removal-selection-title-release =
    { $count ->
        [one] Remove { $count } release from the Library?
       *[other] Remove { $count } releases from the Library?
    }
library-removal-selection-title-single =
    { $count ->
        [one] Remove { $count } single from the Library?
       *[other] Remove { $count } singles from the Library?
    }

# The error comes from the removal command.
library-removal-failed-item = { $title } ({ $error })

# The failures list gives item titles and errors.
library-removal-report-item =
    { $total ->
        [one] The app removed { $removed } of { $total } item.
       *[other] The app removed { $removed } of { $total } items.
    } It could not remove: { $failures }.

# The failures list gives item titles and errors.
library-removal-report-track =
    { $total ->
        [one] The app removed { $removed } of { $total } track.
       *[other] The app removed { $removed } of { $total } tracks.
    } It could not remove: { $failures }.

# The failures list gives item titles and errors.
library-removal-report-release =
    { $total ->
        [one] The app removed { $removed } of { $total } release.
       *[other] The app removed { $removed } of { $total } releases.
    } It could not remove: { $failures }.

# The failures list gives item titles and errors.
library-removal-report-single =
    { $total ->
        [one] The app removed { $removed } of { $total } single.
       *[other] The app removed { $removed } of { $total } singles.
    } It could not remove: { $failures }.
library-index-loading-releases = Loading MusicIndex releases
library-index-loading-recent = Loading recent MusicIndex releases
library-index-loading-artists = Loading MusicIndex artists
library-index-loading-playlists = Loading public playlists
library-index-loading-live = Loading live items
library-index-append-failed-releases = MusicIndex did not answer the request for more releases. The list keeps the loaded releases.
library-index-append-failed-artists = MusicIndex did not answer the request for more artists. The list keeps the loaded artists.
library-index-append-failed-playlists = MusicIndex did not answer the request for more playlists. The list keeps the loaded playlists.
library-index-append-failed-live-items = MusicIndex did not answer the request for more live items. The list keeps the loaded live items.
library-index-first-page-failed-releases = MusicIndex did not answer the release list request. The list shows Library releases only.
library-index-first-page-failed-artists = MusicIndex did not answer the artist list request. The list shows Library artists only.
library-index-first-page-failed-playlists = MusicIndex did not answer the playlist list request. The list shows Library playlists only.
library-index-first-page-failed-live-items = MusicIndex did not answer the live item list request. The list shows Library live items only.
library-index-retry-accessible-releases = Send the MusicIndex release list request again
library-index-retry-accessible-artists = Send the MusicIndex artist list request again
library-index-retry-accessible-playlists = Send the MusicIndex playlist list request again
library-index-retry-accessible-live-items = Send the MusicIndex live item list request again
library-index-load-more-accessible-releases = Load more MusicIndex releases
library-index-load-more-accessible-artists = Load more MusicIndex artists
library-index-load-more-accessible-playlists = Load more MusicIndex playlists
library-index-load-more-accessible-live-items = Load more MusicIndex live items
library-index-retry = Try again
library-index-load-more = Load more

# The summary comes from the recent releases page. The HTTP method and endpoint identify the service call.
library-index-recent-error-detail = { $summary }. { $request }: { $error }

# The HTTP method and endpoint identify the service call. The error comes from the service.
library-index-request-error = { $request }: { $error }

# The error comes from the first service call that did not complete.
library-index-singles-more-errors =
    { $error }. { $count ->
        [one] The request for { $count } more feed also failed
       *[other] The requests for { $count } more feeds also failed
    }
library-group-index-limit = Music Index has more releases of this artist. This page shows the singles of its 1,000 newest releases.
library-group-retry-accessible = Try again to load the Music Index singles of this artist feed
library-group-load-failed = The Music Index singles did not load. The Library singles show.
library-group-loading = Loading Music Index singles
library-group-empty = This artist has fewer than two singles.
library-group-note-feed = Grouped by the artist feed of each single.
library-group-note-name = Grouped by the artist name. A name is not an identity.
library-group-collapse = Hide singles
library-group-expand = Show singles
library-group-summary-name = { $count } singles · By name
library-group-summary-feed = { $count } singles · Artist feed

# The value gives the download status and the available counts.
library-group-row-name-accessible = { $artist }, { $count } singles, { $state }, By name

# The value gives the download status and the available counts.
library-group-row-feed-accessible = { $artist }, { $count } singles, { $state }, Artist feed

# The text gives the release row subtitle.
library-group-matched-row = { $text } · Matched by name

# The text gives the release row accessibility label.
library-group-matched-row-accessible = { $text }, Matched by name
library-group-open-all = All { $count } singles
library-group-open-all-accessible = Open all { $count } singles by { $artist }
library-group-title = Singles by { $artist }
library-group-download =
    { $count ->
        [one] Download { $count } Single
       *[other] Download { $count } Singles
    }
library-group-download-accessible =
    { $count ->
        [one] Download the { $count } single that is not in the Library
       *[other] Download the { $count } singles that are not in the Library
    }
library-group-add-to-playlist = Add to Playlist
library-group-add-to-playlist-accessible = Add the { $count } singles to a playlist
library-playlist-create-accessible = Create a new playlist
library-playlist-choices-back-accessible = Back to playlist choices
library-group-create-playlist-accessible = Create playlist and add singles
library-group-actions-accessible = Singles group actions
library-release-menu-back = Back
library-release-menu-back-accessible = Back to release actions
library-release-menu-create-playlist-accessible = Create playlist and add release
library-release-menu-download-album-accessible = Download the album { $title }
library-release-menu-download-ep-accessible = Download the EP { $title }
library-release-menu-download-single-accessible = Download the single { $title }
library-release-menu-add-album-accessible = Add the album { $title } to a playlist
library-release-menu-add-ep-accessible = Add the EP { $title } to a playlist
library-release-menu-add-single-accessible = Add the single { $title } to a playlist
library-release-menu-remove-album-accessible = Remove the album { $title } from the Library…
library-release-menu-remove-ep-accessible = Remove the EP { $title } from the Library…
library-release-menu-remove-single-accessible = Remove the single { $title } from the Library…
library-release-menu-more = More actions
library-release-menu-more-accessible = More actions for { $title }
library-download-not-in-library = Not in the Library
library-download-in-library = In the Library
library-download-queued = Queued
library-download-downloading = Downloading
library-download-partial = Partly downloaded
library-download-downloaded = Downloaded
library-download-failed = Download failed
library-download-count = { $downloaded } of { $total }
library-download-partial-accessible = { library-download-partial }, { $downloaded } of { $total }

# The value gives the download status and the available counts.
library-download-titled-accessible = { $state }, { $title }
library-artist-group-stated = Stated artists
library-artist-group-inferred = Artists · role from the release
library-artist-group-names = Artist names with no feed
library-artist-group-stated-intro = These feeds state rel="artist".
library-artist-group-inferred-intro = No feed states rel="artist". The releases link back and credit this name.
library-artist-group-names-intro = These names come only from release credits. No artist feed confirms them.

# The heading names the group that this count describes.
library-artist-group-count = { $heading } · { $count }
library-window-count-closed = { $count } Singles
library-window-count-open = { $count }+ Singles
library-window-status-new = New
library-window-status-in-library = In library
library-window-in-library-count = { $count } in library

# The dates give the formatted span of the group.
library-window-closed-accessible =
    { $status ->
        [new] { $title }: { $count } singles, { $dates }, { library-window-status-new }
        [partial] { $title }: { $count } singles, { $dates }, { library-window-status-new }, { $inLibrary } in library
       *[in-library] { $title }: { $count } singles, { $dates }, { library-window-status-in-library }
    }

# The dates give the formatted span of the group.
library-window-open-accessible =
    { $status ->
        [new] { $title }: { $count } or more singles, { $dates }, { library-window-status-new }
        [partial] { $title }: { $count } or more singles, { $dates }, { library-window-status-new }, { $inLibrary } in library
       *[in-library] { $title }: { $count } or more singles, { $dates }, { library-window-status-in-library }
    }

# The values are formatted dates.
library-window-date-span = { $from } to { $to }
library-window-page-empty = The loaded Releases hold no single of this window.
library-window-page-title =
    { $count ->
        [one] { $artist } · { $count } single
       *[other] { $artist } · { $count } singles
    }
library-release-count-total =
    { $count ->
        [one] { $count } release
       *[other] { $count } releases
    }
library-release-count-albums =
    { $count ->
        [one] { $count } album
       *[other] { $count } albums
    }
library-release-count-eps =
    { $count ->
        [one] { $count } EP
       *[other] { $count } EPs
    }
library-release-count-singles =
    { $count ->
        [one] { $count } single
       *[other] { $count } singles
    }
library-release-count-playlists =
    { $count ->
        [one] { $count } playlist
       *[other] { $count } playlists
    }
library-release-count-more = { $count } more
library-artist-row-not-in-library = Not in Library
library-artist-row-by-name = by name
library-artist-row-by-name-accessible = Artist: { $name }, { library-artist-row-by-name }
library-artist-row-accessible = Artist: { $name }
library-artist-row-inferred-accessible = Artist · role from the release: { $name }
library-release-row-untitled = Untitled release
library-release-row-accessible = Release: { $title }
library-row-select-accessible = Select { $title }
library-row-select-mixed-accessible = { $title }, some singles selected
library-selection-create-playlist-accessible = Create playlist and add the selection
library-release-section-open-accessible = Open release page of { $title }
library-removal-selection-review = Review each item below. "Remove" takes every one out of the Library.

# The list gives the names of playlists that contain the item.
library-removal-selection-referring-playlists = In: { $playlists }
library-my-playlist-row-accessible = Playlist: { $name }
library-list-artists-empty = No artists yet
library-list-releases-empty = No releases yet
library-artist-group-show-more = Show more

# The heading names the group with more rows.
library-artist-group-show-more-accessible = Show more: { $heading }
library-unknown-artist = Unknown Artist

## Library view model
library-feed-update-available = Update available
library-readiness-fix-routes = Fix routes
library-readiness-repair-working = Repairing…
library-readiness-repair-state = Repairing routes
library-readiness-publisher-detail = The feed owner must add payment routes.
library-readiness-out-of-date = Payment route in file is out of date. The "Update n file(s)" button writes the stored route.
library-readiness-confirm-removed = Confirm
library-description-show-more = Show more
library-description-show-more-accessible = Show the full description
library-metadata-download-required = Download track to enable
library-artist-row-inferred = Artist · role from the release
library-playlist-rename = Rename
library-playlist-move-up = Move Up
library-playlist-move-down = Move Down
library-playlist-delete-open = Delete…
library-playlist-load-show-cue = Load into Show Cue
library-playlist-replace-show-cue = Replace Show Cue
library-row-kind-track = Track
library-row-kind-release-accessible = Entity type: Release
library-row-kind-track-accessible = Entity type: Track
library-row-in-library-accessible = Library status: In library
library-row-not-in-library-accessible = Library status: Not in library
library-content-empty-title = No content
library-content-empty-detail = No rows are available for this frame.
library-readiness-empty-title = Nothing needs a decision
library-readiness-empty-detail = Tracks, updates and setup that a show needs appear here.
library-row-kind-singles = Singles
library-row-kind-artist = Artist
library-row-kind-playlist = Playlist
library-search-placeholder = Search your library...
library-search-heading = Search Library
library-track-add-to-playlist = Add to playlist
library-track-removing = Removing...
library-playlists-heading = Playlists
library-playlist-create = New Playlist
library-playlist-create-confirm = Add
library-feed-update-checking = Checking...
library-feed-update-check-all = Check all feeds
library-album-empty-status = Album has no tracks
library-feed-removing = Removing feed...
library-musicbrainz-empty = No downloaded tracks to process
library-musicbrainz-lookup-empty = Album lookup: no results, falling back to per-track...
library-feed-check-single = Checking feed...
library-feed-check-current = Feed up to date
library-playlist-track-unavailable = Unavailable
library-playlist-track-drag-accessible = Drag to reorder playlist track
library-playlist-delete-cancel-accessible = Keep the playlist
library-playlist-delete-confirm = Delete
library-playlist-track-unknown = Unknown
library-track-untitled-compact = [untitled]
library-playlist-empty = Empty — add tracks from the library or search
library-playlist-rename-accessible = Rename playlist
library-playlist-rename-save = Save
library-playlist-rename-save-accessible = Save playlist name
library-playlist-rename-cancel = Cancel
library-playlist-rename-cancel-accessible = Cancel playlist rename
library-playlist-delete-accessible = Delete playlist
library-readiness-repair-reason = Repairing payment-route tag.
library-playlist-create-placeholder = New playlist name…
library-loading = Loading library…
library-playlist-show-cue-empty = The playlist has no tracks. The Show cue did not change.
library-track-downloading = Downloading...
library-content-load-more-accessible = Load more recent music
library-content-loading = Loading recent music
library-playlist-rename-placeholder = Playlist name
library-playlist-row-rename-accessible = Rename the playlist "{ $name }"
library-playlist-row-move-up-accessible = Move the playlist "{ $name }" up in the list
library-playlist-row-move-down-accessible = Move the playlist "{ $name }" down in the list
library-playlist-row-delete-accessible = Delete the playlist "{ $name }"
library-playlist-delete-title = Delete the playlist "{ $name }"?
library-playlist-load-show-cue-accessible = Load the playlist "{ $name }" into the Show cue
library-playlist-replace-show-cue-accessible = Replace the Show cue with the playlist "{ $name }"
library-playlist-track-count =
    { $count ->
        [one] { $count } track
       *[other] { $count } tracks
    }
library-readiness-repair-working-accessible = Repairing payment routes for { $title }
library-readiness-fix-routes-accessible = Fix payment routes for { $title }
library-readiness-confirm-removed-accessible = Confirm that the show plays { $title }, which was removed from its feed
library-track-untitled = Untitled

# The cause comes from the readiness report.
library-readiness-row-detail = { $artist } - { $reason }

# The title names the track. The cause comes from the readiness report.
library-readiness-row-accessible = Track: { $title }. { $reason }
library-artist-row-in-library-count = { $count } in Library
library-artist-row-library-by-name =
    { $count ->
        [one] { $count } release · { library-artist-row-by-name }
       *[other] { $count } releases · { library-artist-row-by-name }
    }
library-artist-row-all-by-name = { $count } in Library · { library-artist-row-by-name }
library-list-select-releases-accessible = Select releases
library-list-done-releases-accessible = Done selecting releases
library-list-select-tracks-accessible = Select tracks
library-list-done-tracks-accessible = Done selecting tracks
library-list-select = Select
library-list-done = Done
library-playlist-load-error = Error loading playlists: { $error }
library-playlist-show-cue-error = The Show cue did not change: { $error }
library-playlist-create-error = Error creating playlist: { $error }
library-playlist-rename-error = Error renaming: { $error }
library-playlist-delete-error = Error deleting: { $error }
library-playlist-track-remove-error = Error removing track: { $error }
library-playlist-move-error = Error moving the playlist: { $error }
library-playlist-track-reorder-error = Error reordering: { $error }
library-playlist-rss-check-error = Error starting the RSS check: { $error }
library-album-tracks-error = Error loading album tracks: { $error }
library-playlist-append-error = Error adding to playlist: { $error }
library-operation-error = Error: { $error }
library-feed-update-error = Feed update error: { $error }
library-feed-check-error = Feed check error: { $error }
library-track-count =
    { $count ->
        [one] { $count } library track
       *[other] { $count } library tracks
    }
library-feed-update-apply = Apply updates ({ $count })
library-playlist-append-progress =
    { $count ->
        [one] Downloading { $count } track...
       *[other] Downloading { $count } tracks...
    }

# The counts give the tracks for each result of the command.
library-playlist-append-result = Added { $added } of { $total } to { $name }{ $downloaded ->
        [0] { "" }
       *[other] { " " }(downloaded { $downloaded })
    }{ $failed ->
        [0] { "" }
       *[other] ; { $failed } failed
    }

# The path identifies the file. The warning comes from the download command.
library-download-track-path-warning = Downloaded track: { $path } — { $warning }
library-download-track-path = Downloaded track: { $path }
library-musicbrainz-lookup-progress = MusicBrainz: album lookup for { $count } tracks...
library-musicbrainz-lookup-error = Album lookup failed ({ $error }), falling back to per-track...
library-musicbrainz-stage-progress = MusicBrainz: staging track { $progress }/{ $total } ...
library-musicbrainz-stage-result =
    { $edits ->
        [one] MusicBrainz: staged { $edits } edit across { $tracks } tracks
       *[other] MusicBrainz: staged { $edits } edits across { $tracks } tracks
    }
library-feed-check-progress = Checking { $count } feeds...
library-feed-update-progress = Applying updates to { $count } feed(s)...
library-feed-change-count =
    { $count ->
        [one] { $count } feed changed
       *[other] { $count } feeds changed
    }

# The counts give the results of the feed check and the repairs.
library-feed-check-completion = { $checked ->
        [one] Checked { $checked } feed
       *[other] Checked { $checked } feeds
    }{ $changed ->
        [0] ; all feeds up to date
        [one] ; { $changed } feed changed
       *[other] ; { $changed } feeds changed
    }{ $issues ->
        [0] { "" }
        [one] ; { $issues } feed update issue
       *[other] ; { $issues } feed update issues
    }{ $repair ->
        [none] ; no route repairs needed
       *[attempted] ; { $repaired ->
            [one] repaired { $repaired } route tag
           *[other] repaired { $repaired } route tags
        }; { $needs_routes ->
            [one] { $needs_routes } track needs payment routes from the feed owner
           *[other] { $needs_routes } tracks need payment routes from the feed owner
        }; { $failed } failed
    }

# The ID identifies the track in the Library.
library-readiness-repair-started = Repairing payment routes for track { $id }...

# The ID identifies a track with no title.
library-readiness-track-fallback = track { $id }
library-readiness-repair-success = Repaired payment routes for { $title }
library-readiness-repair-no-upstream = The feed owner must add payment routes for { $title }
library-readiness-repair-skipped = Payment routes already ready for { $title }

# The cause comes from the repair command.
library-readiness-repair-failed = Route repair failed for { $title }: { $reason }
library-playlist-delete-detail =
    { $count ->
        [one] It has { $count } entry. The tracks stay in the Library.
       *[other] It has { $count } entries. The tracks stay in the Library.
    }
library-playlist-detail-tracks = Tracks
library-playlist-detail-duration = Duration
library-playlist-detail-created = Created
library-playlist-detail-modified = Modified
library-playlist-detail-description = Description
library-playlist-detail-track-count = { $count }
library-playlist-track-position = { $position }.
library-download-track-success = Downloaded track

# The text gives the start of the full description.
library-description-preview = { $text }…

## Feed results

library-release-download-skipped =
    { $skipped ->
        [one] The app did not complete the download of { $skipped } track.
       *[other] The app did not complete the download of { $skipped } tracks.
    }
library-release-download-without-guid =
    { $without_guid ->
        [one] The feed has { $without_guid } item with no GUID. The app did not add it.
       *[other] The feed has { $without_guid } items with no GUID. The app did not add them.
    }
library-release-download-incomplete =
    { library-release-download-skipped } { library-release-download-without-guid }
library-feed-update-result =
    { $tracks ->
        [0] Stored no Music Index track record. No audio file changed
        [one] Stored the Music Index record of { $tracks } track. No audio file changed
       *[other] Stored the Music Index record of { $tracks } tracks. No audio file changed
    }
# $errors contains the causes of the feed errors.
library-feed-update-result-errors =
    { $tracks ->
        [0] Stored no Music Index track record. No audio file changed — Feed errors ({ $count }): { $errors }
        [one] Stored the Music Index record of { $tracks } track. No audio file changed — Feed errors ({ $count }): { $errors }
       *[other] Stored the Music Index record of { $tracks } tracks. No audio file changed — Feed errors ({ $count }): { $errors }
    }

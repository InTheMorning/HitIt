## Playlist RSS check
playlist-check-action = Check RSS
playlist-check-accessible = Check the RSS feeds of this playlist
playlist-check-running-accessible = The RSS check of this playlist runs. Wait for its result
playlist-check-empty-accessible = The playlist has no tracks, so it has no RSS feed to check
playlist-check-unavailable-accessible = The RSS check is not available because the background runtime did not start
playlist-check-heading = RSS check
playlist-removed-all = Remove from All Playlists
playlist-copy-feed-url = Copy feed URL
playlist-podping-open = Open podping.me
playlist-check-no-value = no value
playlist-check-explicit-no = No
playlist-check-person-unnamed = A person without a name
playlist-check-recipient-unnamed = A recipient without a name
playlist-check-time-unknown = an unknown time
playlist-check-track-added = Track added
playlist-check-track-removed = Track removed
playlist-check-track-returned = Track returned
playlist-check-field-artwork = Artwork
playlist-check-field-link = Link
playlist-check-field-enclosure = Audio file
playlist-check-field-date = Date
playlist-check-field-album-artist = Album artist
playlist-check-field-persons = Persons
playlist-check-field-nostr = Nostr identity
playlist-check-field-payment-routes = Payment routes
# Keep the RSS element name.
playlist-check-field-publisher = podcast:publisher
playlist-removed-error = Removed from feed on { $time }. Remove it from the playlist, or confirm it in the readiness list.
playlist-removed-menu-accessible = Remove { $title }: choose from this playlist or from all playlists
playlist-removed-all-accessible = Remove { $title } from all playlists
playlist-check-feed-fallback = Feed { $id }
playlist-check-track-fallback = Track { $id }
playlist-copy-feed-accessible = Copy the feed URL of { $feed } to the clipboard
playlist-copy-feed-missing-accessible = The app has no feed URL for { $feed }, so it cannot copy it
playlist-podping-accessible = Open podping.me in the browser for { $feed }
playlist-check-subject = { $feed }: { $track }
playlist-check-changed = Old value: { $old }. New value from RSS: { $new }. The app wrote the new value.
playlist-check-cleared = Old value: { $old }. RSS no longer states this value, so the app cleared it.
playlist-check-download-added-accessible = Download the added track { $subject }
playlist-check-difference-time = Checked at { $time }.
playlist-check-enclosure = { $url } ({ $mime })
playlist-check-track-added-detail = RSS lists a new track. The app stored it without a file. Use Download to get the file.
playlist-check-track-removed-detail = RSS no longer lists this track. The app marked it "removed from feed". The track, its file and its playlist entries stay.
playlist-check-track-returned-detail = RSS lists this track again. The app cleared its "removed from feed" mark.
playlist-check-added-missing-accessible = The added track is no longer stored, so the app cannot download it
playlist-podping-with-address = Music Index has older data for { $feed }. Open podping.me and submit { $address } to ask Music Index to read the feed again. The app sends no podping.
playlist-podping-without-address = Music Index has older data for { $feed }. Open podping.me and submit the feed address to ask Music Index to read the feed again. The app sends no podping.
# The value of `$split` is the share from the RSS feed.
playlist-check-recipient = { $name } { $split }
playlist-check-recipients =
    { $count ->
        [one] { $count } recipient: { $names }
       *[other] { $count } recipients: { $names }
    }
playlist-check-publisher = podcast:publisher feed { $guid } at { $url }
playlist-check-publisher-no-guid = podcast:publisher feed with no GUID at { $url }
playlist-check-publisher-no-url = podcast:publisher feed { $guid }
playlist-check-publisher-no-guid-or-url = podcast:publisher feed with no GUID
playlist-check-host-throttled = The check stopped requests to { $host } after HTTP 429 (Too Many Requests).
playlist-check-host-throttled-wait =
    The check stopped requests to { $host } after HTTP 429 (Too Many Requests). { $seconds ->
        [one] { $host } requested a wait of { $seconds } second.
       *[other] { $host } requested a wait of { $seconds } seconds.
    }
playlist-check-host-wait-limit = The check stopped requests to { $host }. { $host } requested a wait of { $seconds } seconds (Retry-After), and the limit is { $limit } seconds.
playlist-check-differences =
    { $count ->
        [one] The check wrote { $count } RSS value to the stored values.
       *[other] The check wrote { $count } RSS values to the stored values.
    } { $feeds ->
        [one] Music Index has older data for { $feeds } feed.
       *[other] Music Index has older data for { $feeds } feeds.
    } The app keeps each earlier value as evidence and writes no audio tag.
playlist-check-start-button = The Check RSS button started this check at { $time }.
playlist-check-start-playback = Playback from this playlist started this check at { $time }.
playlist-check-start-cue = Loading this playlist into the Show cue started this check at { $time }.
playlist-check-start-feed-update = Check all feeds started this check at { $time }.
playlist-check-reading = The app reads the feeds of the playlist.
playlist-check-progress =
    { $total ->
        [one] { $done } of { $total } feed has a result.
       *[other] { $done } of { $total } feeds have a result.
    } The check continues.
playlist-check-finished-at =
    { $total ->
        [one] The check finished at { $time } with a result for each of { $total } feed.
       *[other] The check finished at { $time } with a result for each of { $total } feeds.
    }
playlist-check-finished =
    { $total ->
        [one] The check finished with a result for each of { $total } feed.
       *[other] The check finished with a result for each of { $total } feeds.
    }
playlist-check-interrupted =
    The app stopped before the check had a result for each feed. { $total ->
        [one] { $done } of { $total } feed has a result.
       *[other] { $done } of { $total } feeds have a result.
    }
playlist-check-failed = The check did not start.
playlist-check-counts = Documents received: { $received }. Not modified: { $unchanged }. Failed: { $failed }. Not checked: { $unchecked }.
# The note is the result stored in the database.
playlist-check-response-with-note = { $result } { $note }
# The note is the result stored in the database.
playlist-check-failed-note = Failed. { $note }
playlist-check-failed-request =
    { $hasHost ->
        [yes] { $hasStatus ->
                [yes] Failed. The request to { $host } failed. HTTP { $status }.
               *[no] Failed. The request to { $host } failed.
            }
       *[no] { $hasStatus ->
                [yes] Failed. The request to the feed host failed. HTTP { $status }.
               *[no] Failed. The request to the feed host failed.
            }
    }
playlist-check-waiting =
    { $hasHost ->
        [yes] Waiting for the request to { $host }.
       *[no] Waiting for the request to the feed host.
    }
playlist-check-received =
    { $hasHost ->
        [yes] { $hasStatus ->
                [yes] { $host } sent the RSS document. The app recorded it. HTTP { $status }.
               *[no] { $host } sent the RSS document. The app recorded it.
            }
       *[no] { $hasStatus ->
                [yes] the feed host sent the RSS document. The app recorded it. HTTP { $status }.
               *[no] the feed host sent the RSS document. The app recorded it.
            }
    }
playlist-check-not-modified =
    { $hasHost ->
        [yes] { $hasStatus ->
                [yes] { $host } reported no change since the last check. HTTP { $status }.
               *[no] { $host } reported no change since the last check.
            }
       *[no] { $hasStatus ->
                [yes] the feed host reported no change since the last check. HTTP { $status }.
               *[no] the feed host reported no change since the last check.
            }
    }
# The note is the complete result stored in the database.
playlist-check-not-checked-note = { $note }
playlist-check-not-checked = Not checked.
# The result is the text from the report row.
playlist-check-failure-event = { $feed }: { $result }
# The cause comes from the database or the task that writes to it.
playlist-check-start-error = The app could not start the RSS check, and it sent no request. Database: { $cause }
# The cause comes from the database or the task that writes to it.
playlist-check-finish-error = The app could not store the finish time of the RSS check. Database: { $cause }
# The cause comes from the database or the task that writes to it.
playlist-check-result-error = The app could not store a feed result of the RSS check. Database: { $cause }
playlist-check-actor-refused = The RSS check actor stopped, or it has too many waiting requests. Try again.

## Download queue
playlist-download-track-no-feed-key = The app did not download { $title }: its feed has no feed GUID and no feed URL.
playlist-download-track-no-guids = The app did not download { $title }: the app needs a feed GUID and a track GUID to read the track from Music Index.
playlist-download-release-no-feed-key = The app did not download { $title }: the release has no feed GUID and no feed URL.
playlist-download-release-no-guid = The app did not download { $title }: the app needs a feed GUID to read the release from Music Index.
playlist-download-removal-blocked = The app did not remove { $title }: a download of this release is queued or running. Remove it after the download ends.
playlist-download-host-wait-limit = { $host } sent HTTP 429 (Too Many Requests) and asked for a wait of { $seconds } seconds. The app stopped the downloads from { $host } for this batch.
playlist-download-tries-exhausted =
    { $host } sent HTTP 429 (Too Many Requests) { $tries ->
        [one] { $tries } time
       *[other] { $tries } times
    }. The app stopped the download of this release.
playlist-download-track-untitled = Untitled track
# The notice comes from the release download service.
playlist-download-release-notice = { $title }: { $notice }
playlist-download-track-missing = The track is no longer stored, so the app cannot download it.
# The cause comes from the database.
playlist-download-track-read-error = The app could not read the track from the database. { $cause }
# The release and track values are GUIDs.
playlist-download-index-track-missing = Music Index gave the release { $release } with no track { $track }.

## Show player and cue

playlist-player-pause = Pause
playlist-player-resume = Resume
playlist-player-start = Start
playlist-player-retry = Retry
playlist-player-starting = Starting
playlist-player-pause-accessible = Pause Show
playlist-player-resume-accessible = Resume Show
playlist-player-start-accessible = Start Show
playlist-player-no-cue-accessible = No Show cue is loaded
playlist-player-starting-accessible = Starting Show
playlist-player-stop = Stop
playlist-player-stop-accessible = Stop Show
playlist-cue-select = Select
playlist-cue-select-accessible = Select Show cue entry
playlist-cue-clear = Clear
playlist-cue-clear-accessible = Clear Show cue
playlist-cue-outside-library = Not in Library
playlist-cue-no-download = Not downloaded
playlist-cue-missing-file = File missing
playlist-cue-played = Played
playlist-cue-playing = Playing
playlist-player-previous = Previous track
playlist-player-next = Next track
playlist-player-repair = Repair playback
playlist-player-repair-accessible = Repair playback for the original track
playlist-player-repair-previous-accessible = Repair playback before the original previous-track action
playlist-player-repair-next-accessible = Repair playback before the original next-track action
playlist-cue-empty = Queue is empty
playlist-cue-play-next = Play next
playlist-cue-row-actions-accessible = Cue row actions
playlist-cue-drag-accessible = Drag "{ $title }" to a new place in the cue
# The description names the cue entry. The cause states why the entry cannot play.
playlist-cue-unavailable-accessible = { $description }. Unavailable: { $reason }
# This value gives the time left in the current track.
playlist-cue-playing-time = Playing, { $duration } left
playlist-cue-move-hint = Drag a row that did not play, or select "Play next". The playing track does not stop.
playlist-cue-row-current = Now playing, { $title }
playlist-cue-row-with-artist = { $title }, by { $artist }
playlist-cue-row-with-duration = { $title }, { $duration }
playlist-cue-row-with-artist-and-duration = { $title }, by { $artist }, { $duration }
playlist-cue-row-current-with-artist = Now playing, { $title }, by { $artist }
playlist-cue-row-current-with-duration = Now playing, { $title }, { $duration }
playlist-cue-row-current-with-artist-and-duration = Now playing, { $title }, by { $artist }, { $duration }

## Live items

playlist-live-empty = Nothing is live now.
playlist-live-open-link = Open link
playlist-live-untitled = Untitled live item
playlist-live-row-accessible = { item-badge-live }, { $title }
playlist-live-row-with-feed-accessible = { item-badge-live }, { $title }, from { $feed }
playlist-live-open-link-accessible = Open the live link of { $title } in the browser
playlist-live-start-and-end = Starts { $start }, ends { $end }
playlist-live-start = Starts { $start }
playlist-live-end = Ends { $end }

## Public playlist pages and copy form

playlist-public-untitled = Untitled playlist
playlist-public-row-accessible = Public playlist, { $title }
playlist-public-claim-accessible = Public playlist, { $title }, { -playlist-claim }
playlist-public-item-untitled = Untitled item
playlist-public-item-position = { $position }. { $title }
playlist-public-item-with-detail = { $position }. { $title }, { $detail }
# The feed title and the relation are values from RSS.
playlist-public-item-feed-and-relation = { $feed }, { $relation }
playlist-public-page-loading = Loading playlist
playlist-public-not-indexed = Not indexed
playlist-public-feed-missing = Music Index does not hold this feed.
playlist-public-load-failed = Music Index did not answer the playlist request.
playlist-public-retry-accessible = Send the Music Index playlist request again
playlist-copy-title = Copy to My Playlists
playlist-copy-confirm = Copy
playlist-copy-confirm-accessible = Copy the public playlist to My Playlists
playlist-copy-cancel = Cancel
playlist-copy-cancel-accessible = Cancel the copy to My Playlists
playlist-copy-name-placeholder = Name of the new playlist
playlist-copy-name-empty = Enter a name for the playlist.
playlist-copy-name-taken = A playlist named "{ $name }" already exists. Enter another name.
playlist-copy-description = Copy { $title } to a new local playlist. The copy downloads no file.
playlist-copy-in-progress = Copying to My Playlists…
playlist-copy-service-empty-name = Playlist name cannot be empty
playlist-copy-no-readable-tracks = The app could not read a track of this playlist, so it made no playlist.
# The total gives the number of tracks in the public playlist. The skipped count gives the tracks that the copy did not include.
playlist-copy-result =
    { $total ->
        [one] Copied { $copied } of { $total } track to { $name }. { $skipped } could not be read.
       *[other] Copied { $copied } of { $total } tracks to { $name }. { $skipped } could not be read.
    }

# The feed on one side gives the link. The feed on the other side has no link.
-playlist-claim = claim

## My playlists

playlist-curation-load-cue = Load into Show cue
playlist-curation-drag-accessible = Drag the playlist "{ $name }" to a new place in the list
playlist-curation-tile-detail = { $kind } · { $count }
playlist-check-difference-heading = { $field }. { $subject }

## Playlist curators

playlist-curator-row-label = Curator
playlist-curator-claim-note = ({ -playlist-claim })
playlist-curator-author-claim = { $author } ({ -playlist-claim })
playlist-curator-other-heading = Other playlists
playlist-curator-loading = Loading playlist curators
playlist-curator-load-failed = Music Index did not answer the playlist curator request.
playlist-curator-retry-accessible = Read the playlist curators again
playlist-curator-page-accessible = { playlist-curator-row-label }, { $title }. Open the feed page
# The date is the date of the newest playlist.
playlist-curator-with-count-and-date = { $role } · { $count } · { $date }
playlist-curator-with-count = { $role } · { $count }
playlist-curator-with-date = { $role } · { $date }
playlist-curator-list-with-count-accessible = { $title }, { $role }, { $count }. Open the feed page
playlist-curator-list-accessible = { $title }, { $role }. Open the feed page

## Playback status

playlist-cue-entry-selected = Show cue entry selected
playlist-cue-selection-error = Show selection error: { $cause }
playlist-cue-move-error = Show cue move error: { $cause }
playlist-player-test-settings-error = App could not read the player settings for the test sound: { $cause }
playlist-player-test-error = Test sound error: { $cause }
playlist-player-test-played = The player played the test sound.
playlist-player-retry-no-player = App has no verified player. Check playback again.
playlist-player-retry-error = App could not retry playback: { $cause }
playlist-player-command-started = Starting { $title }
playlist-player-command-paused = Paused { $title }
playlist-player-command-playing = Playing { $title }
playlist-player-command-selected-next = Selected the next Show cue entry
playlist-player-command-selected-previous = Selected the previous Show cue entry
playlist-player-command-stopped = Playback stopped

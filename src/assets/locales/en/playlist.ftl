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

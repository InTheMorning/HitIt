## Update button

tag-update-button =
    { $count ->
        [one] Update { $count } file
       *[other] Update { $count } files
    }
tag-update-button-accessible =
    { $count ->
        [one] Show the { $count } file whose tags differ from the stored metadata
       *[other] Show the { $count } files whose tags differ from the stored metadata
    }
tag-update-writing =
    { $count ->
        [one] Updating { $count } file
       *[other] Updating { $count } files
    }
tag-update-writing-accessible = The app writes the tags. Wait for the result
tag-update-skips-button = Skipped tag changes ({ $count })
tag-update-skips-button-accessible = Show the skipped tag changes. Select a change to write it

## Confirmation

tag-update-dialog-title =
    { $count ->
        [one] Update { $count } file?
       *[other] Update { $count } files?
    }
tag-update-dialog-write =
    { $count ->
        [one] The app writes the stored metadata to the tags of { $count } file. Each file below shows the frames to write.
       *[other] The app writes the stored metadata to the tags of { $count } files. Each file below shows the frames to write.
    }
tag-update-dialog-held =
    { $count ->
        [one] The app does not write { $count } file: each one is in use by the show or cannot be read.
       *[other] The app does not write { $count } files: each one is in use by the show or cannot be read.
    }
tag-update-dialog-skips-title = Skipped tag changes
tag-update-dialog-skips-message = Each change below is skipped. Select a change to write its stored value to the tag.
tag-update-dialog-cancel-accessible = Close the list and write no file
tag-update-dialog-confirm = Write Tags
tag-update-dialog-confirm-accessible =
    { $count ->
        [one] Write the stored metadata to the tags of { $count } file
       *[other] Write the stored metadata to the tags of { $count } files
    }
tag-update-skips-section = Skipped ({ $count })
tag-update-skips-section-accessible =
    { $count ->
        [one] Show or hide the { $count } skipped tag change. Select a change to write it
       *[other] Show or hide the { $count } skipped tag changes. Select a change to write it
    }

## File and frame changes

tag-update-in-use-mark = In use by the show
tag-update-unreadable-mark = Cannot read
tag-update-unreadable-file = The app cannot read the tags of this file: { $error }

# $title is the title of the track.
tag-update-file-check-accessible = Write all changes of { $title }

# $first and $next are frame names. $first can contain a list of frame names.
tag-update-frame-name-pair = { $first } and { $next }

# $frames contains one or more frame names. $title is the title of the track.
tag-update-group-check-accessible = Write { $frames } of { $title }
tag-update-skip-check-accessible = Write the skipped { $frames } of { $title }

# $frame is the name of the frame that contains the payment route.
tag-update-payment-frame-name = Payment route ({ $frame })

# $name identifies the frame. $expected and $value are the stored value and the file value.
tag-update-frame-change = { $name }: { $expected } (file: { $value })
tag-update-frame-add = { $name }: add { $expected } (file keeps { $value })
tag-update-frame-add-no-value = { $name }: { $expected } (file: no value)
tag-update-frame-remove = { $name }: remove (file: { $value })
tag-update-frame-remove-no-value = { $name }: remove (file: no value)

## Status bar and Inbox reports

tag-update-request-failed = The tag update wrote no file. The background runtime did not accept the request.
tag-update-write-error = The tag update wrote no file. { $error }
tag-update-scan-error = The app could not compare the file tags with the stored metadata. { $error }
tag-update-inbox-has-report = The Inbox has the report.
tag-update-event-written =
    { $count ->
        [one] The app wrote tags to { $count } file.
       *[other] The app wrote tags to { $count } files.
    }
tag-update-not-written =
    { $count ->
        [one] It did not write { $count } file.
       *[other] It did not write { $count } files.
    }

# $at is the recorded time at which the tag write ended.
tag-update-report-written =
    { $count ->
        [one] Tag update at { $at }: the app wrote { $count } file.
       *[other] Tag update at { $at }: the app wrote { $count } files.
    }
tag-update-report-written-time-unknown =
    { $count ->
        [one] Tag update at an unknown time: the app wrote { $count } file.
       *[other] Tag update at an unknown time: the app wrote { $count } files.
    }
tag-update-report-button-count = The button keeps their count.

# $title is the title of the track.
tag-update-report-file-written =
    { $count ->
        [one] Wrote { $count } frame to { $title }.
       *[other] Wrote { $count } frames to { $title }.
    }
tag-update-report-file-in-use = Did not write { $title }. The file is in use by the show.
tag-update-report-file-unreadable = Did not write { $title }. The app cannot read its tags.
tag-update-report-file-failed = Could not write { $title }. { $error }

# $reasons contains the reasons from the tag writer.
tag-update-report-file-skipped = Skipped: { $reasons }.

## Runtime errors

tag-update-skip-record-stopped = The tag skip record stopped: { $error }
tag-update-write-stopped = The tag write stopped: { $error }
tag-update-scan-stopped = The tag scan stopped: { $error }
tag-update-database-lock-unavailable = The database lock is not available.

## Metadata field names

tag-metadata-field-album-feed = Album/Feed
tag-metadata-field-publisher = Publisher
tag-metadata-field-rss-track-guid = RSS track guid
tag-metadata-field-rss-feed-guid = RSS feed guid
tag-metadata-field-nostr-handle = Nostr handle
tag-metadata-field-rss-feed-nostr-handle = RSS feed nostr handle
tag-metadata-field-funding = Funding
tag-metadata-field-label = Label
tag-metadata-field-license-url = License URL
tag-metadata-field-license-name = License name
tag-metadata-field-rss-feed-website = RSS feed website
tag-metadata-field-rss-feed-funding = RSS feed funding
tag-metadata-field-release-date = Release date
tag-metadata-field-release-year = Release year
tag-metadata-field-podcast-image = Podcast Image
tag-metadata-field-transcript = Transcript
tag-metadata-field-transcript-text = Transcript text
tag-metadata-field-value-routes = Payments
tag-metadata-field-album-description = Album description
tag-metadata-field-source-format = Source format
tag-metadata-field-rss-item-pubdate = RSS item pubdate
tag-metadata-field-tempo = Tempo
tag-metadata-field-musicbrainz-recording = MusicBrainz recording
tag-metadata-field-musicbrainz-release = MusicBrainz release
tag-metadata-field-musicbrainz-release-group = MusicBrainz release group
tag-metadata-field-release-country = Release country
tag-metadata-field-release-status = Release status
tag-metadata-field-release-packaging = Release packaging
tag-metadata-field-barcode = Barcode
tag-metadata-field-release-note = Release note
tag-metadata-field-release-type = Release type
tag-metadata-field-release-secondary-types = Release secondary types
tag-metadata-field-media = Media
tag-metadata-field-disc-number = Disc #
tag-metadata-field-disc-subtitle = Disc subtitle
tag-metadata-field-track-note = Track note
tag-metadata-field-isrc = ISRC
tag-metadata-field-license = License
tag-metadata-field-involved-people = Involved people
tag-metadata-field-original-lyricist = Original lyricist
tag-metadata-field-original-artist = Original artist
tag-metadata-field-remixer = Remixer
tag-metadata-field-composer = Composer
tag-metadata-field-lyricist = Lyricist
tag-metadata-field-lead-performer = Lead performer
tag-metadata-field-conductor = Conductor
tag-metadata-field-file-format = File format

# $instrument is the instrument name from the source.
tag-metadata-field-performer = Performer [{ $instrument }]
# $field is a website field heading. $number is the position of the website.
tag-metadata-field-numbered-website = { $field } { $number }

## Metadata groups

tag-metadata-group-identification-release-structure = Identification / release structure
tag-metadata-group-people-credits = People / credits
tag-metadata-group-descriptive-technical-rights-text = Descriptive / technical / rights text
tag-metadata-group-url-link-frames = URL link frames
tag-metadata-group-lyrics-comments-artwork-user-facing-content = Lyrics / comments / artwork / user-facing content
tag-metadata-group-identity-linking-private-registration = Identity / linking / private / registration
tag-metadata-group-timing-seeking-audio-analysis-playback-control = Timing / seeking / audio-analysis / playback-control
tag-metadata-group-music-disc-acquisition-commerce = Music-disc / acquisition / commerce
tag-metadata-group-other = Other metadata

# $heading is the group heading. $count counts the listed frames that the file does not contain.
tag-metadata-group-unused = { $heading } ({ $count } unused)
tag-metadata-group-accessible = Toggle { $heading } metadata group

## Metadata values

# $field is the field heading. $value is the cell summary.
tag-metadata-rss-cell-accessible = { $field }, RSS: { $value }
tag-metadata-file-cell-accessible = { $field }, file tag: { $value }
# $target is an ID3 frame identifier. $fields lists the field names.
tag-metadata-conflict-target = { $target } ({ $fields })
tag-metadata-items-summary =
    { $count ->
        [one] [{ $count } item]
       *[other] [{ $count } items]
    }
tag-metadata-lines-summary = [{ $count } lines]
tag-metadata-contributors-summary =
    { $count ->
        [one] { $count } contributor
       *[other] { $count } contributors
    }
tag-metadata-transcript-summary =
    { $count ->
        [0] Embedded transcript
        [one] Embedded transcript ({ $count } line)
       *[other] Embedded transcript ({ $count } lines)
    }
tag-metadata-synced-transcript-summary =
    { $count ->
        [0] Embedded synced transcript
        [one] Embedded synced transcript ({ $count } line)
       *[other] Embedded synced transcript ({ $count } lines)
    }

## Download warnings

# $declared and $detected are audio format names.
tag-download-format-mismatch = RSS declared { $declared } but file is { $detected }
# $error is the converter error.
tag-download-wav-retained = App retained usable WAV input after conversion failed: { $error }
# $source and $conversion are complete warnings.
tag-download-warnings = { $source }; { $conversion }
# $error is the cause from the tag writer.
tag-download-tmcl-failed = App wrote no TMCL frame: { $error }

# $error is the cause from the tag writer or the file operation.
tag-download-tag-write-failed = App saved the track but could not write its tags: { $error }
tag-download-tags-skipped = App wrote the tags but skipped: { $edits }
tag-download-staging-release-failed = App saved the track but could not release its staging: { $error }. Dismiss retries cleanup of owned staging only.
tag-download-tag-comparison-failed = App saved the track but could not read its tag comparison: { $error }

## Tag edit results

tag-edit-apply-skipped = The app wrote the other tags, but it skipped: { $edits }

## MusicBrainz release picker

# $country is a country code. $format is the release format.
tag-musicbrainz-country-format-tracks =
    { $count ->
        [one] { $country } - { $format } - { $count } track
       *[other] { $country } - { $format } - { $count } tracks
    }
tag-musicbrainz-country-tracks =
    { $count ->
        [one] { $country } - { $count } track
       *[other] { $country } - { $count } tracks
    }
tag-musicbrainz-format-tracks =
    { $count ->
        [one] { $format } - { $count } track
       *[other] { $format } - { $count } tracks
    }
tag-musicbrainz-tracks =
    { $count ->
        [one] { $count } track
       *[other] { $count } tracks
    }
tag-musicbrainz-country-format = { $country } - { $format }
# $summary is the release summary. $release is the release title.
tag-musicbrainz-summary-with-date = { $summary } ({ $date })
tag-musicbrainz-release-option = { $summary } - { $release }
# $local is the local score as a percentage. $score is the MusicBrainz score.
# $id is the release or recording identifier.
tag-musicbrainz-subtitle = Best: #{ $rank } · { $local }% local · { $id }
tag-musicbrainz-subtitle-with-score = Best: #{ $rank } · { $local }% local · { $score } MB · { $id }

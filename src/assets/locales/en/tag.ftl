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

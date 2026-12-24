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

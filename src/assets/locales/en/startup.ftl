## Startup checks

startup-page-title = Startup checks
startup-checking-title = Checking startup requirements
startup-ready-title = Ready to open the app
startup-needs-attention-title = App needs attention before it can open
startup-summary-checking = App is checking configuration, music storage and SQLite. You can close this window; the current storage operation will finish before the process exits.
startup-summary-passed = Core checks passed. Open app will revalidate these settings and prepare any new resources.

## Recovery summary
## `$cause` is the recorded error. `$next_action` is the instruction for this issue.

startup-summary-config-path = App could not locate its configuration: { $cause } { $next_action }
startup-summary-config-read = App tried to read the configuration document: { $cause } { $next_action }
startup-summary-config-field = App checked a configuration setting: { $cause } { $next_action }
startup-summary-music-inspect = App inspected the music directory: { $cause } { $next_action }
startup-summary-music-list = App tried to list the music directory: { $cause } { $next_action }
startup-summary-music-create-probe = App tried to create a music-storage probe: { $cause } { $next_action }
startup-summary-music-write-probe = App tried to write the music-storage probe: { $cause } { $next_action }
startup-summary-music-read-probe = App tried to read back the music-storage probe: { $cause } { $next_action }
startup-summary-music-remove-probe = App tried to remove the music-storage probe: { $cause } { $next_action }
startup-summary-music-setup = App checked first-run music setup: { $cause } { $next_action }
startup-summary-artists = App tried to prepare the music download directory: { $cause } { $next_action }
startup-summary-database-inspect = App inspected the SQLite database path: { $cause } { $next_action }
startup-summary-database-open = App tried to open the SQLite database: { $cause } { $next_action }
startup-summary-database-configure = App tried to configure the SQLite connection: { $cause } { $next_action }
startup-summary-database-schema = App checked the SQLite schema: { $cause } { $next_action }
startup-summary-database-read = App tried to read the SQLite database: { $cause } { $next_action }
startup-summary-database-write-probe = App tested writing to the SQLite database: { $cause } { $next_action }
startup-summary-database-rollback = App tried to roll back the SQLite probe: { $cause } { $next_action }
startup-summary-database-initialize = App tried to prepare SQLite tables: { $cause } { $next_action }
startup-summary-database-migrate = App tried to upgrade the SQLite schema: { $cause } { $next_action }
startup-summary-worker = App could not run the startup worker: { $cause } { $next_action }
startup-summary-window = App could not open the desktop window: { $cause } { $next_action }
startup-summary-activation = App could not activate the existing desktop window: { $cause } { $next_action }

## Startup feedback
## `$request` is the operation number. `$time` is the recorded time in UTC.

startup-feedback-checking = App is checking startup requirements (check { $request }).
startup-feedback-opening = App is preparing to open (request { $request }).
startup-feedback-check-failed = App could not complete check { $request } at { $time }.
startup-feedback-check-finished = App finished check { $request } at { $time }.
startup-feedback-recovery-kept-open = App kept recovery open after open request { $request } at { $time }.

## Recovery actions

startup-copy-report = Copy startup report
startup-copy-report-accessible = Copy the complete startup report
startup-checking = Checking…
startup-checking-accessible = App is checking startup requirements
startup-check-again = Check again
startup-check-again-accessible = Check existing core resources without setup or migration
startup-opening = Opening…
startup-opening-accessible = App is revalidating and preparing to open
startup-open-app = Open app
startup-open-app-accessible = Revalidate and prepare core resources, then open the app
startup-quit = Quit
startup-quit-accessible = Close recovery and exit without opening the app

## Maintenance navigation
## `$page` is the name of a recovery page, Diagnostics page or database task.

startup-recovery-menu = Choose recovery page
startup-recovery-page = Startup
startup-maintenance-show-report = Show report
startup-maintenance-show-instructions = Show instructions
startup-maintenance-open-accessible = Open { $page }
startup-maintenance-open-selected-accessible = Open { $page }, selected

## Audition setup
## `$cause` is the configuration or playback driver error.

startup-audition-config-invalid = Audition configuration is invalid: { $cause }
startup-audition-player-unavailable = Audition player is unavailable: { $cause }

## Background tools notice counts

startup-tools-notice-issues =
    { $issues ->
        [one] { $issues } setup issue
       *[other] { $issues } setup issues
    }
startup-tools-notice-actions =
    { $actions ->
        [one] { $actions } retained action
       *[other] { $actions } retained actions
    }
startup-tools-notice-issues-and-actions =
    { $issues ->
        [one] { $issues } setup issue
       *[other] { $issues } setup issues
    }; { $actions ->
        [one] { $actions } retained action
       *[other] { $actions } retained actions
    }

## Background tools help

startup-tools-review-help = This button opens the original action's controls in Settings. It does not run the action.
startup-tools-repair-help = It does not run the original action.
startup-tools-help-edit-node = Edit node settings opens Configuration repair.
startup-tools-help-edit-player = Edit player settings opens the player configuration in Settings.
startup-tools-help-edit-relay-sender = Edit relay sender settings opens the host configuration in Settings.
startup-tools-help-edit-publication = Edit publication settings opens the drop-file configuration in Settings.
startup-tools-help-edit-encoder = Edit encoder settings opens the encoder configuration in Settings.
startup-tools-help-edit-converter = Edit converter setting opens flac_path in Settings.
startup-tools-help-edit-display = Edit display settings opens the configuration editor in Settings.
startup-tools-help-edit-report = Open report in Settings shows the problem and its available checks.
startup-tools-help-check-endpoint = Check endpoint validates the saved URL without sending a search.
startup-tools-help-check-player = Check player prepares the saved player setup without playing a track.
startup-tools-help-check-relay-sender = Check relay sender reads service state without starting or stopping a service.
startup-tools-help-check-publication = Check publication folder tests directory access without publishing metadata.
startup-tools-help-check-encoder = Check encoder reads encoder status without connecting or disconnecting the stream.
startup-tools-help-check-converter = Check converter setting freshly tests the saved executables without converting a file.
startup-tools-help-check-display = Check display settings validates and applies the saved display configuration.
startup-tools-help-check-runtime = Check again starts the app's background runtime without repeating a previous action.
startup-tools-help-check-thumbnails = Check again retries the thumbnail cleanup scan.
startup-tools-help-check-report = The report explains which resource needs a check.

## Background tools buttons and accessible names

startup-tools-open-settings = Open Settings
startup-tools-open-report = View tools in Settings
startup-tools-open-report-accessible = Open Background tools in Settings without checking or retrying an action
startup-tools-review = View action in Settings
startup-tools-verify = Check setup
startup-tools-retry = Run original action
startup-tools-dismiss = Dismiss
startup-tools-copy-report-accessible = Copy the complete background tools report
startup-tools-action-unavailable-accessible = { $action }: Unavailable original action
startup-tools-action-accessible = { $action }: { $original }
startup-tools-edit-node-settings = Edit node settings
startup-tools-edit-player-settings = Edit player settings
startup-tools-edit-relay-sender-settings = Edit relay sender settings
startup-tools-edit-publication-settings = Edit publication settings
startup-tools-edit-encoder-settings = Edit encoder settings
startup-tools-edit-converter-setting = Edit converter setting
startup-tools-edit-display-settings = Edit display settings
startup-tools-open-report-in-settings = Open report in Settings
startup-tools-check-endpoint = Check endpoint
startup-tools-check-player = Check player
startup-tools-check-relay-sender = Check relay sender
startup-tools-check-publication-folder = Check publication folder
startup-tools-check-encoder = Check encoder
startup-tools-check-converter-setting = Check converter setting
startup-tools-check-display-settings = Check display settings
startup-tools-view-conversion-actions = View conversion actions
startup-tools-view-download-actions = View download actions
startup-tools-view-storage-actions = View storage actions
startup-tools-view-search-actions = View search actions
startup-tools-view-playback-actions = View playback actions
startup-tools-view-service-actions = View service actions
startup-tools-view-event-actions = View event actions
startup-tools-view-stream-actions = View stream actions
startup-tools-redownload-original-track = Redownload original track
startup-tools-retry-original-conversion = Retry original conversion
startup-tools-retry-original-track = Retry original track
startup-tools-run-search-again = Run search again
startup-tools-start-selected-show-cue-entry = Start selected Show cue entry
startup-tools-pause-original-track = Pause original track
startup-tools-resume-original-track = Resume original track
startup-tools-play-next-track = Play next track
startup-tools-play-previous-track = Play previous track
startup-tools-start-relay-sender = Start relay sender
startup-tools-stop-relay-sender = Stop relay sender
startup-tools-clear-relay-sender-failure = Clear relay sender failure
startup-tools-start-producer = Start producer
startup-tools-stop-producer = Stop producer
startup-tools-clear-producer-failure = Clear producer failure
startup-tools-create-event = Create event
startup-tools-replace-event = Replace event
startup-tools-attach-event = Attach event
startup-tools-detach-event = Detach event
startup-tools-check-event = Check event
startup-tools-read-event-targets = Read event targets
startup-tools-refresh-event = Refresh event
startup-tools-connect-stream = Connect stream
startup-tools-disconnect-stream = Disconnect stream

## Background tools feedback
## The check number is an identifier. The time is the recorded time in UTC.

startup-tools-check-finished = App finished check { $request } for { $tool } at { $time }.

## Background tools names

startup-tools-name-background-runtime = Background runtime
startup-tools-name-thumbnail-maintenance = Thumbnail maintenance
startup-tools-name-built-in-playback = Built-in playback
startup-tools-name-relay-sender-host = Relay sender host
startup-tools-name-drop-file-publication = Drop-file publication
startup-tools-name-stream-encoder = Stream encoder
startup-tools-name-presentation-settings = Presentation settings
startup-tools-name-local-file-bindings = Local file bindings

## Background tools observations
## The cause is the recorded operating system or configuration error.

startup-tools-runtime-failed = App could not start its background runtime. Operating system error: { $cause }.
startup-tools-cache-worker-failed = App could not start its thumbnail cleanup worker. Operating system error: { $cause }.
startup-tools-cache-prune-failed = App could not finish scanning or removing old thumbnail files. Operating system error: { $cause }.
startup-tools-worker-unavailable = App could not run this check on its independent maintenance worker.
startup-tools-configuration-failed = { $cause }. App did not change this setting. Ordinary configuration saves remain paused.
startup-tools-preparation-failed = App could not prepare { $tool } from its configured resource.
startup-tools-mpv-missing = mpv is not installed. Install mpv, then choose Check player in Settings.
startup-tools-paths-failed = App could not finish repairing local file paths. App rechecked music storage and SQLite and kept the library open.

## Background tools retry help
## This value is the name on the retry button.

startup-tools-run-help-redownload = { $action } downloads the same original enclosure again because retained input could not be reused; it preserves the original edits and library entry.
startup-tools-run-help-redownload-checked = { $action } downloads the same original enclosure again because retained input could not be reused; it preserves the original edits and library entry after a successful setup check.
startup-tools-run-help-reuse-input = { $action } validates and reuses the original track's input, preserves its edits, and updates its existing library entry.
startup-tools-run-help-reuse-input-checked = { $action } validates and reuses the original track's input, preserves its edits, and updates its existing library entry after a successful setup check.
startup-tools-run-help-search-checked = { $action } sends this original query after a successful setup check.
startup-tools-run-help-playback-checked = { $action } runs the original playback command after a successful setup check.
startup-tools-run-help-service-checked = { $action } sends the original service command after a successful setup check.
startup-tools-run-help-event-checked = { $action } runs the original event command after a successful setup check.
startup-tools-run-help-stream-checked = { $action } sends the original stream command after a successful setup check.

## Retained action titles
## The operation and role are recorded identifiers. The track number is an identifier.

startup-tools-retained-conversion = { $failure }: { $title } (track { $track })
startup-tools-retained-search = Index search: { $query }
startup-tools-retained-playback = Playback { $operation }, original track { $track }
startup-tools-retained-service = { $operation } { $role } on { $host }, original event { $event }
startup-tools-retained-event = { $operation } original event { $event }, relay sender { $host }, target { $target }
startup-tools-retained-stream = { $operation } stream encoder, original server { $server }
startup-tools-retained-kind-download = Download
startup-tools-retained-kind-conversion = Conversion
startup-tools-retained-kind-storage = Storage
startup-tools-original-track-unavailable = unavailable
startup-tools-original-event-none = none
startup-tools-original-event-new = new event
startup-tools-original-target-none = not applicable
startup-tools-original-server-selected = encoder's selected server
startup-tools-original-host-unavailable = unavailable original host
startup-tools-original-host = { $name } ({ $instance })

## Retained action summaries
## The time is the recorded time in UTC. The result is the recorded operation result.

startup-tools-retained-result = [{ $time }] { $title }. { $result }
startup-tools-retained-running = [{ $time }] { $title }. App is running the original action.
startup-tools-retained-checked = [{ $time }] { $title }. Setup check passed. { $action } is available in Settings.
startup-tools-retained-waiting = [{ $time }] { $title }. App retained the original action. Its setup needs a successful check before it can run.

## Configuration repair instructions

startup-configuration-explanation = Load the current configuration file. Edit the draft. Validate the draft before you save it. Save preserves the original in a separate backup. Save does not retry an operation. For core changes, end the app session first. After you save, choose Check again. Choose Open app when the checks pass.
startup-configuration-close-help = Press Esc to select Close editor. Press Enter or Space to close the editor. App keeps your draft until you quit.

## Configuration repair progress

startup-configuration-working-load = App is reading the configuration file and recording its revision.
startup-configuration-working-validate = App is validating the draft and testing any changed music and database paths.
startup-configuration-working-test-converter = App is testing the selected FLAC executable and PATH ffmpeg. Each version check may take up to five seconds.
startup-configuration-working-save = App is validating the draft, preserving the original and saving the correction.

## Configuration repair actions

startup-configuration-edit = Edit configuration
startup-configuration-reload = Reload file (discard draft)
startup-configuration-close = Close editor
startup-configuration-reopen = Reopen editor
startup-configuration-validate = Test draft and paths
startup-configuration-test-converters = Test converters
startup-configuration-save = Save correction
startup-configuration-copy-draft = Copy draft (redacted)
startup-configuration-copy-report = Copy repair report

## Converter setting at load

# The path is the FLAC executable from the loaded configuration.
startup-converter-configured-path = FLAC setting when the editor loaded: { $path }. Test converters uses the draft below.
startup-converter-configured-unset = FLAC setting when the editor loaded: unset; use flac on PATH. Test converters uses the draft below.
startup-converter-configured-invalid = FLAC setting when the editor loaded: invalid flac_path; correct the draft before testing. Test converters uses the draft below.

## Configuration field instructions

startup-configuration-input-document = Document text. Correct the TOML syntax at the reported line and column.
# The field is a configuration key such as flac_path.
startup-configuration-input-text = { $field }: enter the value as text, without quotes. Other edited fields stay in this draft.
# The field is a configuration key such as flac_path.
startup-configuration-input-toml = { $field }: edit the TOML value assignment below. Leave blank to remove this optional field. Other edited fields stay in this draft.

## Converter setup instructions

startup-converter-help = Enter the FLAC executable path below, or leave it blank to find flac on PATH. Test converters checks this draft and PATH ffmpeg without saving or converting a track. Save correction preserves the original configuration. Reload file to edit again after saving.
startup-converter-installation = To install FLAC or ffmpeg, use your Linux distribution's package tools and documentation. This app does not install software. After installation, press Test converters again. A newly available executable must be in the app's existing PATH, or entered as the FLAC path here.

## App session instructions and status

startup-session-explanation = End this app session to open recovery and maintenance. App commands and built-in playback will stop. Unsaved Settings edits will be discarded. External relay sender and encoder services will keep running.
startup-session-waiting = App is finishing its work and releasing its database connections. Maintenance cannot start until they are released.
# The session number is an identifier.
startup-session-generation = Current app session: { $session }

## App session actions and accessible names

startup-session-end = End app session
startup-session-end-accessible = Stop this app's work and built-in playback, then open recovery and maintenance
startup-session-retrying = Retrying drain…
startup-session-retrying-accessible = App is waiting again for this session to finish and release its resources
startup-session-retry = Retry drain
startup-session-retry-accessible = Wait again for this app session to finish and release its resources
startup-session-copy-report = Copy report
startup-session-copy-report-accessible = Copy the complete session-maintenance report
startup-session-quit-accessible = Close the app; outstanding work must still finish before the process exits

## Log controls and status

startup-log-latest = Go to latest
startup-log-latest-accessible = Go to the latest log entry and resume following
startup-log-anchor-lost = Earlier text is no longer available. Showing the oldest available entry.
startup-log-paused = Following paused
startup-log-following = Following latest entries
startup-log-compact-anchor-lost = History changed
startup-log-compact-paused = Paused
startup-log-compact-following = Following

## Section disclosure hints

# These hints follow collapsible section headings.
startup-section-disclosure-show = show
# These hints follow collapsible section headings.
startup-section-disclosure-hide = hide

## Database task menu

startup-database-task-check = Check
startup-database-task-backup = Backup
startup-database-task-preserve = Preserve files
startup-database-task-restore = Restore
startup-database-task-repair = Repair upgrade
startup-database-task-menu = Choose database task

## Database instructions

startup-database-help-check =
    1. Choose Use configured database, or enter the path of an existing database.
    2. Choose Check database.
    3. Read the Report. App does not change the database during this check.
startup-database-help-backup =
    1. Select the source database.
    2. Enter a new backup filename in an existing folder.
    3. Choose Back up database. App checks the backup before it saves the file. App does not overwrite an existing file.
startup-database-help-preserve =
    1. Select the source database.
    2. Enter a new preservation directory.
    3. Choose End app session.
    4. Choose Preserve database files.
    App copies the database and journal files after it obtains exclusive access. This file copy is not a verified backup. SQLite can recover journals or checkpoint data when it opens or closes the database.
startup-database-help-restore =
    1. Enter the path of a standalone backup.
    2. Enter a new preservation directory.
    3. Choose Review restore.
    4. Read the destination and replacement scope in the Report.
    5. Choose Restore database only when the review matches your intent.
    For an older valid backup, choose Upgrade backup. App migrates a separate candidate, then returns to the review. App does not change the chosen backup. Restore replaces the configured database, regardless of the source selected on Check. App preserves its original database before replacement. App does not change music files or broadcaster token files. A candidate is a temporary copy that App checks before installation.
startup-database-help-repair =
    1. Choose Use configured database.
    2. Choose Check database.
    3. Read the Report.
    4. Enter a new preservation directory.
    5. Choose End app session if a session is active.
    6. Choose Repair interrupted upgrade when App offers this action.
    App preserves the original before it completes migration 11 in a separate candidate. App checks the records and event selections before installation. An unsupported schema does not permit this repair.
startup-database-limits-install = Installation has a 60-second limit. Final checks can take another 60 seconds, including after cancellation. Cancel waits for a known result before App releases database access.
startup-database-limits-preserve = App waits up to five seconds for exclusive SQLite access. File preservation has a 60-second limit. Cancel waits for a known result before App releases database access.
startup-database-limits-check-backup = Checks and backups each have a 60-second limit. Cancel waits for a known result before App releases database access.
startup-database-scope = A database backup contains database records, including committed WAL data. It does not include music files or broadcaster token files. Checks and backups do not change the source database or select a different library.
# The values are paths from the current restore review.
startup-database-restore-confirmation =
    Ready for explicit Restore database.
    Chosen backup: { $backup }
    Configured database to replace: { $destination }
    Preservation directory: { $preservation }
    Validated candidate: { $candidate }
    This replaces database records only. Keep the preservation directory to recover the previous database. Changes to the backup, destination, configuration or session require a new review.

## Database fields

startup-database-field-backup-destination = New backup file
startup-database-field-preservation-destination = New preservation directory
startup-database-field-source-missing = Add the database path.
startup-database-field-backup-destination-missing = Add the backup file path.
startup-database-field-preservation-destination-missing = Add the directory path.
startup-database-field-restore-source-missing = Add the backup path.
startup-database-field-source = Existing database path
startup-database-field-restore-source = Chosen restore backup path

## Database actions

startup-database-action-configured-source = Use configured database
startup-database-action-configured-source-accessible = Read the configured database path without checking or changing the database
startup-database-action-check = Check database
startup-database-action-check-accessible = Inspect the selected database without changing its contents or schema
startup-database-action-backup = Back up database
startup-database-action-backup-accessible = Save a verified database snapshot at the new backup path
startup-database-action-end-session-accessible = Stop app work and close database connections before preserving files
startup-database-action-preserve = Preserve database files
startup-database-action-preserve-accessible = Preserve database and journal files under exclusive access; this is not a verified backup
startup-database-action-upgrade-backup = Upgrade backup
startup-database-action-upgrade-backup-accessible = Upgrade a separate candidate from the chosen older backup using the normal migrations, then review restore
startup-database-action-repair-upgrade = Repair interrupted upgrade
startup-database-action-repair-upgrade-accessible = Preserve the configured database and complete migration 11 broadcast_event_selection in a validated candidate before installation
startup-database-action-review-restore = Review restore
startup-database-action-review-restore-accessible = Validate the chosen backup and review the configured destination and preservation directory
startup-database-action-restore = Restore database
startup-database-action-restore-accessible = Replace the reviewed configured database after ending the app session and preserving its original data
startup-database-action-cancel = Cancel
startup-database-action-cancel-accessible = Request cancellation of the running database operation
startup-database-action-copy-report = Copy database report
startup-database-action-copy-report-accessible = Copy the complete database maintenance report

## Database status

startup-database-status-worker-unavailable = The independent maintenance worker is unavailable. Copy the available report and restart the app after freeing system resources.
startup-database-status-suspended = App is checking core resources. Database tools will be available when that operation finishes.
startup-database-status-cancelling = App requested cancellation. Waiting for the database operation to finish and report cleanup.
startup-database-status-working = App is working on the selected database. Navigation remains available.

## Conversion results

# $path is the local file path. $warning is a complete download warning.
# "none" means that there is no warning.
startup-tools-conversion-wav-retained =
    { $warning ->
        [none] App kept usable WAV { $path } in the library. Conversion did not complete. Open converter setup, check it, then retry this track.
       *[other] App kept usable WAV { $path } in the library. { $warning } Open converter setup, check it, then retry this track.
    }
startup-tools-conversion-flac =
    { $warning ->
        [none] FLAC converted the original track. App updated its existing library entry: { $path }.
       *[other] FLAC converted the original track. App updated its existing library entry: { $path }. { $warning }
    }
startup-tools-conversion-ffmpeg =
    { $warning ->
        [none] ffmpeg fallback converted the original track. App updated its existing library entry: { $path }.
       *[other] ffmpeg fallback converted the original track. App updated its existing library entry: { $path }. { $warning }
    }
startup-tools-conversion-not-required =
    { $warning ->
        [none] App completed the original track: { $path }.
       *[other] App completed the original track: { $path }. { $warning }
    }
# `$kind` identifies the operation. `$input` identifies the input condition.
# `$error` gives the cause.
startup-tools-conversion-failure =
    { $kind ->
        [download] App could not download the original enclosure: { $error }.
        [conversion] App could not convert the WAV input: { $error }.
        [database] App could not complete the library database operation for this track: { $error }.
       *[file] App could not complete the music file operation for this track: { $error }.
    } { $input ->
        [retained] Available input is retained for this session.
        [deleted] App deleted the downloaded input.
       *[missing] App has no retained input for this track.
    }
startup-tools-conversion-running = App is retrying the original track with its retained edits.

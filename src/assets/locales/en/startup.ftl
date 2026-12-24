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

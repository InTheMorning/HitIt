## Settings navigation and sections.
settings-tab-general-accessible = Show General settings
settings-tab-audio-accessible = Show Audio settings
settings-tab-library-accessible = Show Library settings
settings-tab-studio-accessible = Show Studio settings
settings-tab-diagnostics-accessible = Show Diagnostics tools
settings-tab-general = General
settings-tab-audio = Audio
settings-tab-library = Library
settings-tab-studio = Studio
settings-tab-diagnostics = Diagnostics
settings-section-appearance = Appearance
settings-section-defaults = Defaults
settings-section-show-player = Show player
settings-section-music-index = Music Index
settings-section-files = Files
settings-section-audio-cache = Audio cache
settings-diagnostic-menu-accessible = Choose diagnostics page
settings-diagnostic-database = Database
settings-diagnostic-configuration = Configuration
settings-diagnostic-background = Background tools
settings-diagnostic-session = App session

## Settings fields and help.
settings-node-required = Add the node address.
settings-field-scale = UI scale
settings-field-player = Show player
settings-field-mpv-status = mpv status
settings-field-test-sound = Test sound
settings-field-theme = Theme
settings-field-node-address = Node address
settings-field-index-override = Index override
settings-field-image-cache-override = Image cache override
settings-field-relay-override = Relay override
settings-field-music-directory = Music directory
settings-field-converter-path = Audio converter
settings-field-defaults = Default values
settings-field-cached-files = Cached files
settings-field-database-tools = Database tools
settings-help-scale = Scales the interface. Applies immediately; click Save to persist.
settings-help-player = "No sound" is for tests only. Nothing plays, and the Show cannot start.
settings-help-test-sound = Play a tone to check the speakers.
settings-help-theme = Applies immediately. Click Save to persist.
settings-help-node-address = The address of a Music Index node, for example https://musicindex.org.
settings-help-music-directory = Current session folder. Open Configuration repair to test and save a different existing folder after ending this session.
settings-help-converter-path = Test FLAC and ffmpeg availability, edit the FLAC executable path, and save it with an original-file backup in Converter setup.
settings-help-defaults = Resets the General and Library settings to the defaults and saves them.
settings-help-cached-files = Files that a Library removal moved out of the music folder. Delete removes a file for good.
settings-help-index-override = HitIt uses this base for Index requests.
settings-help-image-cache-override = HitIt stores this base for a later image cache client.
settings-help-relay-override = HitIt uses this base to create broadcast events.
settings-converter-path-unset = Not set

## Settings actions and confirmation.
settings-defaults-confirm-title = Use the default settings?
settings-defaults-confirm-body = This resets the General and Library settings to the defaults and saves them. You cannot undo this.
settings-defaults-cancel-accessible = Keep the current settings
settings-defaults-confirm = Use Defaults
settings-defaults-confirm-accessible = Reset and save the General and Library defaults
settings-version-copy = Copy
settings-version-copy-accessible = Copy the version line
settings-configuration-repair = Configuration repair
settings-configuration-repair-accessible = Open Configuration repair
settings-converter-setup-accessible = Open Converter setup to edit and test the FLAC executable path
settings-defaults-open = Use Defaults…
settings-defaults-open-accessible = Reset and save General and Library defaults
settings-save = Save
settings-save-accessible = Save General and Library settings
settings-node-reset = Reset
settings-node-reset-accessible = Reset the node address and overrides
settings-audio-continue = Continue
settings-audio-continue-accessible = Continue to Music
settings-converter-setup = Converter setup
settings-save-scope = Save applies General and Library controls together. Use Defaults resets and saves these controls; core paths use Configuration repair.

## Node checks and errors.
settings-node-worker-stopped = HitIt could not check the node. Open HitIt again.
settings-node-checking = Checking the node…
settings-node-error-scheme = The address must start with https://.
settings-node-error-form = This is not a valid web address.
settings-node-error-not-private = An http address must use a private IP address, for example http://192.168.1.20:8008.
settings-node-error-list-request = HitIt could not read the service list of { $node }: { $cause }.
settings-node-error-list-json = The service list of { $node } is not valid JSON.
settings-node-error-list-version = The service list of { $node } does not have version 1.
settings-node-error-list-index = The service list of { $node } has no index address.
settings-node-error-list-base-index = The service list of { $node } has an index address that is not valid.
settings-node-error-list-base-image-cache = The service list of { $node } has an image cache address that is not valid.
settings-node-error-list-base-lyrics = The service list of { $node } has a lyrics address that is not valid.
settings-node-error-list-base-relay = The service list of { $node } has a relay address that is not valid.
settings-node-error-capabilities-request = HitIt could not reach the index at { $index }: { $cause }.
# The status is an HTTP status code.
settings-node-error-capabilities-status = The index at { $index } gave HTTP { $status }.
# The cause is the error of the file operation.
settings-node-store-error = HitIt could not save the service bases: { $cause }

## Scale, theme and player choices.
settings-scale-xs = XS
settings-scale-xs-accessible = Extra small UI scale
settings-scale-s = S
settings-scale-s-accessible = Small UI scale
settings-scale-m = M
settings-scale-m-accessible = Medium UI scale
settings-scale-l = L
settings-scale-l-accessible = Large UI scale
settings-scale-xl = XL
settings-scale-xl-accessible = Extra large UI scale
settings-theme-system = System
settings-theme-system-accessible = System theme profile
settings-theme-dark = Dark
settings-theme-dark-accessible = Dark theme profile
settings-theme-light = Light
settings-theme-light-accessible = Light theme profile
settings-theme-high-contrast-dark = High Contrast Dark
settings-theme-high-contrast-dark-accessible = High Contrast Dark theme profile
settings-theme-high-contrast-light = High Contrast Light
settings-theme-high-contrast-light-accessible = High Contrast Light theme profile
settings-player-mpv = Speakers of this computer (mpv)
settings-player-mpv-accessible = Speakers of this computer (mpv). Play the Show through mpv on this computer.
settings-player-null = No sound
settings-player-null-accessible = No sound. For tests only. Nothing plays, and the Show cannot start.

## Audio setup and test sound.
settings-audio-save-failed = App could not save the player settings.
settings-audio-save-retry = App could not save the player settings. Try again.
settings-mpv-check-again = Check again
settings-mpv-check-accessible = Check again whether mpv is installed
settings-test-play = Play test sound
settings-test-yes = Yes
settings-test-no = No
settings-test-yes-accessible = Yes, I heard the test sound
settings-test-no-accessible = No, I did not hear the test sound
settings-test-question = Did you hear the test sound?
settings-audio-load-failed = App could not load the player settings: { $cause }
settings-audio-no-sound-reason = No sound is selected. Select a player in Settings, Audio.
settings-audio-first-start-title = Set up sound
settings-audio-first-start-text = HitIt plays your show through a player program on this computer.
settings-test-active-refusal = The test sound is not available while the Show plays or is paused. Stop the Show first.
settings-test-running-refusal = The test sound is already playing.
settings-test-not-heard = Check the volume, the system output device and the mpv state.
settings-mpv-unchecked = The app checks mpv.
# mpv supplies the version text.
settings-mpv-installed = mpv is installed: { $version }
settings-mpv-missing = mpv is not installed. mpv is a free program that plays audio. HitIt needs it for sound. Install mpv with the software tool of your system, then select Check again.
settings-mpv-start-failed = mpv did not start: { $cause }
settings-mpv-worker-unavailable = mpv did not start: the background worker is not available.
settings-test-heard = You heard the test sound.

## Cached files and deletion.
settings-cache-delete-open = Delete…
settings-cache-delete-all-open = Delete All Cached…
settings-cache-delete-all-open-accessible = Delete all cached music files
settings-cache-delete = Delete
settings-cache-delete-all = Delete All
settings-cache-delete-message = You cannot undo this. To use the music again, download it again.
settings-cache-delete-cancel-accessible = Keep the cached files
settings-cache-delete-open-accessible = Delete cached file for { $title }
settings-cache-delete-title = Delete the cached file of "{ $title }"?
settings-cache-delete-accessible = Delete the cached file of "{ $title }"
settings-cache-delete-all-title =
    { $count ->
        [one] Delete { $count } cached file?
       *[other] Delete { $count } cached files?
    }
settings-cache-delete-all-accessible =
    { $count ->
        [one] Delete { $count } cached file
       *[other] Delete { $count } cached files
    }
# The count is the number of files in the audio cache.
settings-cache-count = Cached files ({ $count })
settings-cache-not-read = App has not read the cached-file list.
settings-cache-not-read-retained = App has not read the cached-file list. App is showing the last loaded list.
settings-cache-loading-retained = App is reading the cached-file list. App is showing the last loaded list.
settings-cache-loading = App is reading the cached-file list.
settings-cache-unavailable-retained = App could not read the cached-file list because background tools are unavailable. Choose Check again in Diagnostics, Background tools. App is showing the last loaded list.
settings-cache-unavailable = App could not read the cached-file list because background tools are unavailable. Choose Check again in Diagnostics, Background tools.
settings-cache-failed-retained = App could not read the cached-file list from the database. Reopen Settings to try again. App is showing the last loaded list.
settings-cache-failed = App could not read the cached-file list from the database. Reopen Settings to try again.
settings-cache-empty = No cached files.

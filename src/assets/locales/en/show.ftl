## Show page and panel
show-page-select-playlist = Select a playlist for your show.
show-page-unchecked = Not checked
show-page-unavailable = Show status unavailable
show-page-unavailable-detail = App needs its background runtime to read show status. Use Check again in Background tools.
show-panel-open = Open
show-panel-close = Close
show-panel-cue-title = Cuelist
show-panel-open-accessible = Open show side panel
show-panel-close-accessible = Close show side panel
show-panel-return-cue-accessible = Return show side panel to cuelist
show-transport-idle = Idle
show-transport-paused = Paused
show-card-failed = Failed
show-card-attention = Attention
show-card-ready = Ready
show-card-not-ready = Not ready
show-card-repair-needed = Setup needs attention
show-card-source = Source
show-card-live-metadata = Live Metadata
show-card-stream = Stream
show-transport-failed = Failed
show-card-accessible = { $title }, { $state }, { $primary }
show-card-with-detail-accessible = { $title }, { $state }, { $primary }, { $secondary }

## Source and readiness
show-source-host-summary = { $host } - { $state }
show-source-reachable = Reachable
show-source-reachable-detail = Host accepts broadcast control.
show-source-not-reachable = Not reachable
show-source-not-reachable-detail = Host cannot be reached.
show-source-unknown-detail = Host reachability has not been checked.
show-source-unknown-host = Unknown host
show-source-repair-needed = The Show cue is not ready
show-source-select-mpv = Select mpv in Settings, Audio
show-source-not-ready = Source is not ready
show-source-empty-cue = No tracks in the cue
show-source-add-cue = Add tracks to the cue.
show-source-unavailable = Readiness unavailable
show-source-empty-library = No local tracks
show-source-empty-library-detail = Library has no downloaded tracks to check.
show-source-ready-cue-detail = Each track in the cue has payment routes.
show-source-ready-library-detail = Every scanned Library track carries payment routes.
show-source-checking = Checking readiness
show-source-checking-detail = Reading local library payment-route tags.
show-source-issues-accessible = Open broadcast readiness issues in Music
show-source-ready-detail = Every scanned track carries payment routes.
show-source-unknown = Unknown
show-source-issues-open = Open
show-source-cue-ready =
    { $count ->
        [one] { $count } track ready
       *[other] { $count } tracks ready
    }
show-source-library-ready =
    { $count ->
        [one] { $count } Library track ready
       *[other] { $count } Library tracks ready
    }
show-source-cue-not-checked =
    { $count ->
        [one] { $count } track not checked
       *[other] { $count } tracks not checked
    }
show-source-library-not-checked =
    { $count ->
        [one] { $count } Library track not checked
       *[other] { $count } Library tracks not checked
    }
show-source-cue-not-ready =
    { $count ->
        [one] { $count } track not ready
       *[other] { $count } tracks not ready
    }
show-source-library-not-ready =
    { $count ->
        [one] { $count } Library track not ready
       *[other] { $count } Library tracks not ready
    }
show-source-problem-not-checked =
    { $count ->
        [one] { $count } not checked
       *[other] { $count } not checked
    }
show-source-problem-removed-from-feed =
    { $count ->
        [one] { $count } removed from feed
       *[other] { $count } removed from feed
    }
show-source-problem-route-out-of-date =
    { $count ->
        [one] { $count } with an out-of-date payment route
       *[other] { $count } with an out-of-date payment route
    }
show-source-problem-no-route-tag =
    { $count ->
        [one] { $count } without payment routes
       *[other] { $count } without payment routes
    }
show-source-problem-no-routes-upstream =
    { $count ->
        [one] { $count } needs relay sender routes
       *[other] { $count } need relay sender routes
    }
show-source-problem-file-missing =
    { $count ->
        [one] { $count } with a missing file
       *[other] { $count } with a missing file
    }
show-source-problem-not-downloaded =
    { $count ->
        [one] { $count } not downloaded
       *[other] { $count } not downloaded
    }
# The separator goes between track counts in the readiness summary.
show-source-problem-separator = { ", " }
# The parts list each readiness problem with its track count.
show-source-problem-summary = { $parts }.

## Player, instances and on-air actions
show-instance-none = No show instance is selected. Make or select a show instance.
show-instance-select = Make or select a show instance
show-instance-station-host-refusal = A station host has no show instances. Select the host of the DJ computer
show-instance-service-select = Start, Stop and Reset act on a show instance. Make or select a show instance.
show-instance-mixxx-track-data = The show sends track data only from the next track that starts in Mixxx.
show-instance-dj-grants = DJ grants…
show-instance-dj-grants-accessible = Manage the station DJ grants
show-go-retry = Try again
show-go-action = Go on air
show-go-title = Go on air now?
show-go-no-event = No event is selected
show-go-metadata-not-ready = Live Metadata is not ready
show-end-part-music = The music
show-end-part-stream = The stream. Listeners hear nothing after this.
show-end-part-relay = The track names to the relay
show-end-part-recording = The recording of the stream
show-end-part-show-services = The producer and the relay sender of the show instance
show-end-part-private-producer = The producer of the private instance starts again
show-end-relay-note = The show information stays until the relay removes it. Podcast apps can show the show as live for some time.
show-end-cue-note = The Show cue stays as it is.
show-end-mixxx-note = Mixxx keeps running. HitIt does not stop it.
show-end-countdown-notice = The last track ended. The show ends in 60 seconds.
show-end-studio-feed-note = Podcast apps get the end of the show from the feed.
show-instance-station-selection = Station instance: { $instance }
show-instance-private-selection = Selected: { $instance }. It is the private instance.
show-instance-show-selection = Selected show instance: { $instance }
show-instance-private-cause = { $instance } is the private instance. Select a show instance
show-instance-stop-title = Stop station instance { $instance }?
show-instance-stop-message = Stop acts on the station instance { $instance }. The listeners pay nobody until the next start.
# The instance is a name. The unit states can be different.
show-instance-services = { $instance }: relay sender { $relay }, producer { $producer }
show-instance-services-with-mixxx = { $instance }: relay sender { $relay }, producer { $producer }. Holds Mixxx
show-go-listeners-track = Listeners hear "{ $title }" after the stream connects.
show-go-listeners-no-track = Listeners hear "the selected track" after the stream connects.
# The cause can come from the service layer.
show-go-unavailable-accessible = Go on air. { $cause }
show-go-studio-announcement = Studio announces "{ $title }" as live to podcast apps.
show-end-studio-item = "{ $title }" ends in Studio. It cannot go live again.
show-go-station-connect-audio = Connect the DJ audio to the station first.
show-go-station-hear-dj = The station event plays the DJ only after the audio is connected.
# The values are instance names.
show-go-mixxx-switch = HitIt stops the producer of { $private } and starts the producer of { $instance }.
show-go-mixxx-prior-track = A track that started before the switch gets no link.

## Publisher services and logs
show-logs-event-title = Event · { $event }
show-service-active = Active
show-service-inactive = Inactive
show-service-starting = Starting
show-service-stopping = Stopping
show-service-program-not-installed = ssh not installed
show-service-no-unit = Unit file not found.
show-service-install-ssh = ssh is not installed on this computer. Install OpenSSH, then check again.
show-service-unclassified = The service manager reported a state this app does not know.
show-service-running-detail = Unit is running.
show-service-stopped-detail = Unit is stopped.
show-service-starting-detail = Unit is starting.
show-service-stopping-detail = Unit is stopping.
show-service-working-detail = Waiting for the service manager.
show-service-unavailable = Status unavailable
show-service-start = Start
show-service-stop = Stop
show-service-reset = Reset
show-service-repair = Repair tool
show-service-repair-accessible = Repair the original relay sender operation
show-service-relay-sender = Relay sender
show-service-producer = Producer
show-metadata-ready = Live Metadata: ready
show-metadata-not-ready = Live Metadata: not ready
show-metadata-event-loading = Event: loading
show-metadata-all-ready = Event, Producer, Relay sender: ready
show-logs-action = Logs
show-logs-close-accessible = Close logs
show-logs-reading-service = Reading service logs…
show-logs-reading = Reading logs
show-logs-empty = No log lines returned.
show-logs-failed = Log read failed
show-service-failed = Failed
show-service-unknown = Unknown
show-service-working = Working
show-service-not-installed = Not installed
show-service-not-reachable = Not reachable
show-logs-close = Close
# The service manager gives the cause.
show-service-failure-detail = Reason: { $cause }
show-service-summary =
    { $role ->
        [relay-sender] Relay sender: { $state }
       *[producer] Producer: { $state }
    }
show-service-start-accessible =
    { $role ->
        [relay-sender] Start Relay sender service
       *[producer] Start Producer service
    }
show-service-stop-accessible =
    { $role ->
        [relay-sender] Stop Relay sender service
       *[producer] Stop Producer service
    }
show-service-reset-accessible =
    { $role ->
        [relay-sender] Reset failed Relay sender service
       *[producer] Reset failed Producer service
    }
show-service-logs-accessible =
    { $role ->
        [relay-sender] Open Relay sender service logs
       *[producer] Open Producer service logs
    }
show-logs-service-count =
    { $count ->
        [one] { $count } log line
       *[other] { $count } log lines
    }
show-logs-event-count =
    { $count ->
        [one] { $count } line
       *[other] { $count } lines
    }

## Stream and encoder
show-stream-server-summary = { $server } - { $state }
show-stream-not-ready = Stream is not ready
show-stream-unconfigured = The encoder is not configured
show-stream-connected-elsewhere = Connected outside HitIt
show-stream-unknown-signal = Signal state unknown
show-stream-unknown-connection = Unknown connection
show-stream-connected = Connected
show-stream-connected-detail = Encoder is feeding the stream.
show-stream-connecting = Connecting
show-stream-connecting-detail = Encoder is connecting.
show-stream-disconnected = Disconnected
show-stream-disconnected-detail = Encoder is not feeding the stream.
show-stream-working-detail = Waiting for the encoder.
show-stream-no-control = Encoder control is not available.
show-stream-not-reachable-detail = Encoder control did not answer.
show-stream-unclassified = Encoder status is not classified.
show-stream-sound-present = Sound reaches the stream
show-stream-sound-present-detail = butt reports an audio signal at its input.
show-stream-silent = The stream gets silence
show-stream-silent-detail = butt reports no audio signal at its input.
show-stream-sound-unknown = Sound at the stream is not known
show-stream-sound-unknown-detail = butt did not report its input signal.
show-stream-recording = Recording
show-stream-recording-detail = Encoder is writing an episode file.
show-stream-recording-stopped = Stopped
show-stream-recording-stopped-detail = Encoder recording is stopped.
show-stream-recording-unknown = Recording unknown
show-stream-recording-unknown-detail = Encoder did not report recording state.
show-stream-listeners-detail = Reported by the stream server.
show-stream-listeners-unknown = Listeners unknown
show-stream-listeners-unknown-detail = Encoder did not report a useful count.
show-stream-connect = Connect
show-stream-connect-accessible = Connect stream encoder
show-stream-disconnect = Disconnect
show-stream-disconnect-accessible = Disconnect stream encoder
show-stream-repair = Repair encoder
show-stream-repair-connect-accessible = Repair the original encoder connection
show-stream-repair-disconnect-accessible = Repair the original encoder disconnection
show-stream-working = Working
show-stream-no-control-state = Not installed
show-stream-not-reachable = Not reachable
show-stream-unknown = Unknown
show-stream-listener-count =
    { $count ->
        [one] { $count } listener
       *[other] { $count } listeners
    }

## Events and targets
show-event-title = Event
show-event-created = Created
show-event-reserved = Reserved
show-event-none = No event
show-event-none-detail = No broadcast event is selected.
show-event-unknown-detail = The app has not confirmed whether the relay still has this event.
show-event-live = Live
show-event-live-detail = Relay accepts this event.
show-event-dead = Dead
show-event-dead-detail = Relay no longer has this event.
show-event-register-working = Registering event…
show-event-register-success = Event registered. Token file saved.
show-event-check-working = Checking event…
show-event-check-success = Event check complete.
show-event-current-missing = No live event is selected
show-event-selection-empty = No event selected
show-event-target-no-event = No broadcast event selected.
show-event-target-different = The configured relay sender target does not carry this event.
show-event-target-unknown = Target unknown
show-event-target-unread = Target list has not been read.
show-event-target-commands-missing = Target commands unavailable
show-event-target-commands-detail = Relay sender target commands are not installed.
show-event-target-host-unreachable = Relay sender not reachable
show-event-target-host-unreachable-detail = Target list cannot be read from the host.
show-event-target-list-failed = Target list failed
show-event-target-empty-name = Relay sender returned an empty target name.
show-event-target-attached-detail = This target carries the selected event.
show-event-target-not-attached-summary = not attached
show-event-create = Create
show-event-create-accessible = Create broadcast event
show-event-replace = Replace
show-event-replace-accessible = Replace dead broadcast event
show-event-retry-check = Retry check
show-event-check = Check
show-event-check-accessible = Check whether the relay still has the selected event
show-event-copy-tag = Copy feed tag
show-event-copy-tag-no-host-accessible = Copy listener feed tag. The stored relay endpoint of this event has no host.
show-event-copy-tag-accessible = Copy listener feed tag
show-event-attach = Attach
show-event-attach-accessible = Attach selected event to relay sender target
show-event-detach = Detach
show-event-detach-accessible = Detach selected event from relay sender target
show-event-add-reserved = Add reserved event
show-event-add-reserved-accessible = Add a reserved relay event from its event ID and token file
show-event-token-missing = Token file is missing locally; copy it to the relay sender host.
show-event-repair = Repair action
show-event-replacing = Replacing
show-event-creating = Creating
show-event-detaching = Detaching
show-event-attaching = Attaching
show-event-loading = Loading
show-event-unavailable = Events unavailable
show-event-selection-unavailable = Event unavailable
show-event-check-failed = Check failed
show-event-checking = Checking
show-event-target-unset = Target not set
show-event-target-attached = Attached
show-event-target-not-attached = Not attached
show-event-commands-unavailable = Commands unavailable
show-event-target-read-failed = Target read failed
show-event-retry-registry = Retry events
show-event-retry-targets = Retry config
show-event-check-again = Check again
show-event-check-again-accessible = Check whether the relay still has this event and read the publisher configuration again
show-event-picker-choose = Choose an event
show-event-selection-failed = Could not save the event choice. Open Logs.
show-event-creation-failed = Could not create the event. Open Logs.
show-event-configuration-failed = Publisher configuration action failed. Open Logs.
show-event-dead-reserved-hint = The relay no longer has this reserved event. Reserve a new event with the relay command, then add it.
show-event-form-show-name = Show name
show-event-form-id = Event ID
show-event-form-id-required = Add the event ID.
show-event-form-token-path = Token file path
show-event-form-token-path-required = Add the token file path.
show-event-form-label = Label (optional)
show-event-form-add-working = Checking the event and the token file…
show-instance-form-name = Instance name
show-instance-form-name-required = Add an instance name.
show-instance-form-target = Target name
show-instance-form-target-required = Add a target name.
show-instance-form-event-required = Select a reserved event.
show-event-unknown = Unknown
show-event-target-not-reachable = Not reachable
# The event registration command gives the cause.
show-event-register-failed = Registration failed: { $cause }
# The event check gives the cause.
show-event-check-failure = Event check failed: { $cause }
show-metadata-event-summary = Event: { $state }
show-event-attach-replace-accessible = Attach this event; replace { $event } on target { $target } and restart the relay sender
show-event-target-summary = { $event } - { $state }
show-event-attach-target-accessible = Attach selected event to relay sender target { $target }
show-event-detach-target-accessible = Detach selected event from relay sender target { $target }
show-event-creating-accessible = Creating event; controls unavailable until the request finishes
show-event-replacing-accessible = Replacing event; controls unavailable until the request finishes
show-event-attaching-accessible = Attaching event; controls unavailable until the request finishes
show-event-detaching-accessible = Detaching event; controls unavailable until the request finishes
show-event-checking-accessible = Checking event; controls unavailable until the request finishes
show-event-picker-selected-configured = { $name } · Selected · Configured
show-event-picker-selected = { $name } · Selected
show-event-picker-configured = { $name } · Configured
# The ID is the short ID of the event.
show-event-picker-detail = { $date } · { $state } · { $kind } · { $id }
# The value gives the date, state, type, and short ID of the event.
show-event-picker-entry-accessible = Select event { $name }, { $detail }, full ID { $id }
show-event-picker-date-and-id = { $date } · { $id }
show-event-picker-accessible = Choose stored event, { $name }
show-event-target-replace-hint = Publisher configured for { $event }. Attach replaces it.
show-event-add-success = Added reserved event { $event }. The relay has it.
# The relay check gives the cause.
show-event-add-unknown = Added reserved event { $event } with the status Unknown. The relay check failed: { $cause }
# The event selection command gives the cause.
show-event-add-selection-error = HitIt could not select the event: { $cause }
# The reserved event command gives the cause.
show-event-add-failed = No row stored. { $cause }
show-event-repair-create = Repair before Create broadcast event
show-event-repair-replace = Repair before Replace dead broadcast event
show-event-repair-check-again = Repair before Check whether the relay still has this event and read the publisher configuration again
show-event-repair-check = Repair before Check whether the relay still has the selected event
show-event-repair-targets = Repair before Retry config
show-event-repair-registry = Repair before Retry events
show-event-repair-add-reserved = Repair before Add a reserved relay event from its event ID and token file
show-event-repair-attach-replace = Repair before Attach this event; replace { $event } on target { $target } and restart the relay sender
show-event-repair-attach = Repair before Attach selected event to relay sender target
show-event-repair-attach-target = Repair before Attach selected event to relay sender target { $target }
show-event-repair-detach-target = Repair before Detach selected event from relay sender target { $target }
show-event-repair-detach = Repair before Detach selected event from relay sender target

## Show confirmations
show-dialog-cancel = Cancel
show-go-cancel-accessible = Cancel going on air
show-go-confirm-accessible = Start the show stream
show-end-title = End show?
show-end-cancel-accessible = Keep the show on air
show-end-action = End show
show-end-confirm-accessible = End the show
show-cue-clear-title = Clear the Show cue?
show-cue-clear-message = This removes the stored cue.
show-cue-clear-cancel-accessible = Keep the Show cue
show-cue-clear-confirm-accessible = Clear the Show cue
show-instance-stop-cancel-accessible = Keep the station unit running
show-go-information-off = Show information: off. Podcast apps do not show this show.
# The instance is a station instance name.
show-instance-stop-confirm-accessible =
    { $role ->
        [relay-sender] Stop the relay sender of station instance { $instance }
       *[producer] Stop the producer of station instance { $instance }
    }

## Show command feedback
show-playback-stop-failed = Show playback could not stop.
show-sequence-step-unavailable = This step could not start.
show-go-event-not-live = The event is not live.
show-go-instance-required = Make or select a show instance.
show-recording-no-target = The recording could not start: no encoder or show instance.
show-playback-unavailable = Show playback is not available.
show-cue-selection-empty = The Show cue has no selected entry.
show-go-stream-not-connected = The stream did not connect.
show-service-retry-busy = App is already running a command for this relay sender. Check again when it finishes.
show-service-retry-complete = App completed the original service command. Check the service report for its observed state.
show-stream-retry-busy = App is already running an encoder command.
show-event-retry-refresh = Use the current event's Check action to refresh its report.
show-event-retry-unavailable = App did not retry this event action because its current readiness no longer permits it. Check the original event.
show-target-retry-unavailable = App did not retry this target mutation because current event readiness no longer permits it. Check the original event and target.
show-target-retry-no-state = App did not retry the event target because its event state is not loaded. Check the original event again.
show-target-no-state = Event target command error: event state is not loaded
show-target-retry-selection-changed = App did not retry the event target because its original event is no longer selected.
show-target-no-event = Event target command error: no broadcast event selected
show-target-retry-target-unavailable = App did not retry the event target because its original relay sender or target is unavailable. Check it again.
show-target-retry-no-instance = App did not retry the event target because no show instance is selected.
show-target-no-instance = Event target command error: make or select a show instance
show-target-retry-busy = App is already running a relay sender command. Check again after it finishes.
show-source-readiness-unavailable = Broadcast readiness is not available yet
show-event-retry-complete = App completed the original event command. See the Event report for the command and selection results.
show-instance-service-no-selection = No show instance is selected. Make or select a show instance, then try again.
show-cue-clear-error = Show cue clear error: { $cause }
show-status-error = Show status error: { $cause }
show-service-command-error = Relay sender command error: { $cause }
show-logs-error = Relay sender log error: { $cause }
show-target-command-error = Event target command error: { $cause }
show-stream-command-error = Stream command error: { $cause }
show-source-readiness-open-error = Error opening broadcast readiness: { $cause }
show-service-retry-error = App could not complete the original service command: { $cause }
show-event-retry-check-error = App could not check the original event: { $cause }
show-instance-event-mismatch = The show instance { $instance } does not have the selected event. Select the event of { $instance }.

## Encoder server names
show-stream-default-server = Encoder default
show-stream-configuration-unavailable = Configuration unavailable
show-stream-configuration-absent = Not configured

## Reserved event and target dialogs
show-reserved-name-needed = Type a show name to see the relay command.
show-reserved-no-token-folder = The token folder of HitIt is not known.
show-reserved-invalid-name = Use only letters, digits, - and _ in the show name. Do not start it with a dot.
show-reserved-instructions = Reserve the event with the relay command. Then enter its event ID and the token file here. HitIt does not copy or change the token file.
show-dialog-close = Close
show-reserved-close-accessible = Close the dialog without adding a reserved event
show-reserved-add-confirm = Add
show-reserved-add-confirm-accessible = Add the reserved event to the event list
show-reserved-token-placeholder = Absolute path of the token file
show-reserved-label-placeholder = Label
show-reserved-relay-command = Relay command
show-reserved-copy = Copy
show-reserved-copy-accessible = Copy the relay command
show-target-replace-title = Replace the event on the target?
show-target-replace-cancel-accessible = Keep the event on the target
show-target-replace-confirm = Replace event
show-target-replace-existing = Event on the target
show-target-replace-selected = Selected event
show-target-replace-message = Target { $target } carries a different event. Attach replaces it with the selected event and restarts the relay sender.
show-target-replace-accessible = Replace the event on target { $target } with the selected event
show-go-target-refusal = Go on air stopped. Target { $target } carries event { $current }, and the selected event is { $selected }. Use Attach in the Live Metadata inspector to replace it.

## Make and change show instance dialogs
show-instance-player-unavailable = The player is not available.
show-instance-no-reserved-event = The registry has no reserved event. Add a reserved event first.
show-instance-instructions = Enter the name of the instance and the target. Select one reserved event. The setup helper writes the event into the instance configuration.
show-instance-setup-working = The setup helper runs.
show-instance-make = Make show instance
show-instance-close-accessible = Close the dialog without a new show instance
show-instance-make-confirm = Make
show-instance-make-confirm-accessible = Make the show instance with the setup helper
show-instance-change-title = Change the instance?
show-instance-change-cancel-accessible = Keep the instance as it is
show-instance-change-confirm = Change instance
show-instance-drop-folder-error = The drop folder is not ready: { $cause }
show-instance-change-message = Instance { $instance } exists. Its configuration changes to the event { $event }. The setup helper runs again with --force.
# The value is the full ID from the registry.
show-instance-choice-id = Event ID { $event }
show-instance-choice-accessible = Use event { $event } for the show instance
show-instance-made = Instance { $instance } is made and selected. Close the dialog.
show-instance-exists = Instance { $instance } exists. Click Make again to confirm the change.
show-instance-setup-failed = The setup helper failed: { $cause }
show-instance-change-accessible = Change instance { $instance } with --force

## Show shell and card details
show-end-now = End show now
show-end-keep-on-air = Keep on air
show-cue-playlist-accessible = Playlist: { $name }
show-end-countdown-seconds =
    { $count ->
        [one] { $count } second left
       *[other] { $count } seconds left
    }
show-detail-status = Status
show-detail-status-summary = { $primary } · { $secondary }
show-source-host = Host
show-source-reachability = Reachability
show-source-open-playlists = Open playlists
show-source-readiness = Readiness
show-source-no-snapshot = No readiness snapshot is available.
show-player-picker-accessible = Select the player of the show
show-instance-picker-accessible = Select the show instance
show-information-turn-off = Show information: on. Turn off
show-information-turn-on = Show information: off. Turn on
show-event-more-accessible = More event actions
show-event-more = More
show-stream-server = Server
show-stream-connection = Connection
show-stream-signal = Signal
show-stream-recording-field = Recording
show-stream-listeners = Listeners
show-stream-recording-elapsed = Recording elapsed
show-stream-recording-file = Recording file
show-stream-encoder-song = Encoder song
show-stream-elapsed = Stream elapsed
show-stream-change = Change
show-detail-missing = Detail unavailable
show-detail-no-data = The selected card no longer has current data.
show-player-picker = Player: { $player }
show-player-choice-accessible = Play the show with { $player }
show-event-kind = Kind: { $kind }
show-instance-picker-empty = Show instance: None
show-instance-picker = Show instance: { $instance }
# The value is an instance name.
show-instance-picker-private = { $instance } (private instance)
show-instance-picker-private-accessible = Select instance { $instance } (private instance)
show-instance-picker-choice-accessible = Select instance { $instance }

## Mixxx and encoder command feedback
# The holder and instance are names. The commands give the causes.
show-mixxx-switch-holder = { $holder } holds Mixxx. { $cause }
show-mixxx-switch-restart-failed = { $cause } The producer of { $instance } did not start again: { $restart_error }
show-mixxx-switch-holder-and-restart-failed = { $holder } holds Mixxx. { $cause } The producer of { $instance } did not start again: { $restart_error }
show-mixxx-start-private-error = Start the producer of { $instance }: { $cause }
show-mixxx-stop-unit-error = Stop { $unit }: { $cause }
show-recording-start-error = Start the recording: { $cause }
show-recording-stop-error = Stop the recording: { $cause }
show-stream-connect-error = connect stream encoder: { $cause }
show-stream-disconnect-error = disconnect stream encoder: { $cause }

## Publisher command failures
# The service manager gives the cause.
show-service-operation-failed =
    { $operation ->
        [start] { $role ->
            [relay-sender] start relay sender: { $cause }
           *[producer] start producer: { $cause }
        }
        [stop] { $role ->
            [relay-sender] stop relay sender: { $cause }
           *[producer] stop producer: { $cause }
        }
       *[reset] { $role ->
            [relay-sender] reset relay sender: { $cause }
           *[producer] reset producer: { $cause }
        }
    }
show-logs-service-command-failed =
    { $role ->
        [relay-sender] read relay sender logs: { $cause }
       *[producer] read producer logs: { $cause }
    }

## Event report

# The $event value is the relay identifier.
# The $subject value selects the sentence.
show-report-saved-details = Saved event details
show-report-time-unavailable = Time unavailable
show-report-selected = App selected event { $event }.
show-report-event-name = Event name: { $name }
show-report-stored = App stored event { $event }.
show-report-check-endpoint = App checks this event at relay { $relay }.
show-report-token-location = App stores this event's token at { $path }.
show-report-last-saved =
    { $state ->
        [none] App last saved event { $event } as No event.
        [unknown] App last saved event { $event } as Unknown.
        [live] App last saved event { $event } as Live.
       *[dead] App last saved event { $event } as Dead.
    }
show-report-no-saved-answer = App has no saved answer about whether relay { $relay } still has event { $event }.
show-report-feed-tag = Feed tag for event { $event }:
show-report-feed-tag-unavailable = App cannot make the feed tag for event { $event }, because its relay endpoint { $relay } has no usable host.
show-report-no-selection = App has no available event selected.
show-report-relay-configuration = Relay sender configuration: { $publisher }
show-report-relay-target = Relay sender target: { $target }
show-report-registry-failed = App could not read the saved event list.
show-report-technical-detail = Technical detail: { $detail }
show-report-no-actions = App has no recorded event actions in this session.
show-report-latest-results = Latest result for each action in this app session
show-report-target-not-configured = App has no relay sender target name configured.
show-report-target-event = Relay sender target { $target } uses event { $event }.
show-report-target-missing = Relay sender has no target named { $target }.
show-report-target-duplicate = Relay sender listed multiple targets named { $target }. App cannot confirm which event that target uses.
show-report-target-unknown = App has not read relay sender target { $target } yet.
show-report-target-commands-unavailable = Relay sender does not provide the commands needed to read target { $target }.
show-report-target-unreachable = App could not reach the relay sender to read target { $target }.
show-report-target-failed = App could not read relay sender target { $target }. App cannot confirm which event it uses.
show-report-registration-working = App started creating a new event. App is waiting for the result.
show-report-registration-succeeded =
    { $subject ->
        [event] App created event { $event } at relay { $relay }.
       *[none] App created an event at the configured relay.
    }
show-report-registration-token-saved = App saved the token for event { $event } at { $path }.
show-report-registration-failed = App could not finish creating and saving a new event. Inspect the technical detail before retrying.
show-report-selection-working =
    { $subject ->
        [event] App is saving event { $event } as your selected event.
       *[none] App is saving your event selection.
    }
show-report-selection-succeeded =
    { $subject ->
        [event] App saved event { $event } as your selected event.
       *[none] App saved your event selection.
    }
show-report-selection-failed =
    { $subject ->
        [event] App could not save event { $event } as your selected event.
       *[none] App could not save your event selection.
    }
show-report-check-working =
    { $subject ->
        [event] App started checking whether relay { $relay } still has event { $event }. App is waiting for the result.
       *[none] App started checking whether the configured relay still has the selected event. App is waiting for the result.
    }
show-report-target-read-working = App is reading the target list from relay sender { $publisher }.
show-report-target-read-succeeded = App read the target list from relay sender { $publisher }.
show-report-target-read-failed = App could not read target { $target } from relay sender { $publisher }. App cannot confirm which event that target uses.
show-report-check-live = Relay { $relay } returned metadata for event { $event }.
show-report-check-dead = Relay { $relay } reported event { $event } missing (HTTP 404).
show-report-check-unconfirmed = App has no confirmed relay answer for event { $event }.
show-report-check-saved =
    { $state ->
        [none] App saved event { $event } as No event.
        [unknown] App saved event { $event } as Unknown.
        [live] App saved event { $event } as Live.
       *[dead] App saved event { $event } as Dead.
    }
show-report-check-no-response =
    { $subject ->
        [event] App received no HTTP response from relay { $relay } for event { $event }.
       *[none] App received no HTTP response from the configured relay for the selected event.
    }
# The status value is an HTTP status code written as text.
show-report-check-unreadable =
    { $subject ->
        [event] Relay { $relay } answered HTTP { $status } for event { $event }, but the app could not read its metadata.
       *[none] The configured relay answered HTTP { $status } for the selected event, but the app could not read its metadata.
    }
show-report-check-http-failed =
    { $subject ->
        [event] Relay { $relay } answered HTTP { $status } for event { $event }. App could not confirm whether the relay still has this event.
       *[none] The configured relay answered HTTP { $status } for the selected event. App could not confirm whether the relay still has this event.
    }
show-report-check-save-live-failed =
    { $subject ->
        [event] Relay { $relay } returned metadata for event { $event }. App could not finish saving that answer.
       *[none] The configured relay returned metadata for the selected event. App could not finish saving that answer.
    }
show-report-check-save-dead-failed =
    { $subject ->
        [event] Relay { $relay } reported event { $event } missing (HTTP 404). App could not finish saving that answer.
       *[none] The configured relay reported the selected event missing (HTTP 404). App could not finish saving that answer.
    }
show-report-check-save-unconfirmed-failed =
    { $subject ->
        [event] App could not save the relay answer for event { $event }.
       *[none] App could not save the relay answer for the selected event.
    }
show-report-check-incomplete =
    { $subject ->
        [event] App could not complete the check for event { $event } at relay { $relay }.
       *[none] App could not complete the check for the selected event at the configured relay.
    }
show-report-check-kept =
    { $state ->
        [none] App kept the saved status of event { $event } as No event.
        [unknown] App kept the saved status of event { $event } as Unknown.
        [live] App kept the saved status of event { $event } as Live.
       *[dead] App kept the saved status of event { $event } as Dead.
    }
show-report-attach-working =
    { $subject ->
        [event] App asked to attach event { $event } to target { $target } on relay sender { $publisher } and restart the relay sender. App is waiting for the result.
       *[none] App asked to attach the selected event to target { $target } on relay sender { $publisher } and restart the relay sender. App is waiting for the result.
    }
show-report-attach-succeeded =
    { $subject ->
        [event] Relay sender accepted the request to attach event { $event } to target { $target } on relay sender { $publisher } and restart. Its current service badge reports whether it is running.
       *[none] Relay sender accepted the request to attach the selected event to target { $target } on relay sender { $publisher } and restart. Its current service badge reports whether it is running.
    }
show-report-attach-failed =
    { $subject ->
        [event] App could not finish the request to attach event { $event } to target { $target } on relay sender { $publisher } and restart the relay sender. The target may already have changed.
       *[none] App could not finish the request to attach the selected event to target { $target } on relay sender { $publisher } and restart the relay sender. The target may already have changed.
    }
show-report-detach-working =
    { $subject ->
        [event] App asked to remove event { $event } from target { $target } on relay sender { $publisher } and restart the relay sender. App is waiting for the result.
       *[none] App asked to remove the selected event from target { $target } on relay sender { $publisher } and restart the relay sender. App is waiting for the result.
    }
show-report-detach-succeeded =
    { $subject ->
        [event] Relay sender accepted the request to remove event { $event } from target { $target } on relay sender { $publisher } and restart. Its current service badge reports whether it is running.
       *[none] Relay sender accepted the request to remove the selected event from target { $target } on relay sender { $publisher } and restart. Its current service badge reports whether it is running.
    }
show-report-detach-failed =
    { $subject ->
        [event] App could not finish the request to remove event { $event } from target { $target } on relay sender { $publisher } and restart the relay sender. The target may already have changed.
       *[none] App could not finish the request to remove the selected event from target { $target } on relay sender { $publisher } and restart the relay sender. The target may already have changed.
    }

## Audition player

show-audition-simulation = Audition simulation (no audio)
show-audition-stopped = Audition stopped
show-audition-starting = Audition starting
show-audition-playing = Audition playing
show-audition-simulation-playing = Audition simulation playing
show-audition-paused = Audition paused
show-audition-simulation-paused = Audition simulation paused
show-audition-start = Audition
show-audition-start-accessible = Start audition on the monitor output
show-audition-pause-accessible = Pause audition
show-audition-resume-accessible = Resume audition
show-audition-seek = Seek
show-audition-seek-accessible = Seek within the audition track
show-audition-stop-accessible = Stop audition
show-audition-poll-lock-failed = Audition player lock failed.
show-audition-needs-tracks = Audition needs at least one track.
show-audition-needs-one-album = Audition needs tracks from one album.
show-audition-not-playing = Audition is not playing.
show-audition-not-paused = Audition is not paused.
show-audition-no-active-track = Audition has no active track.
show-audition-missing-file = Audition audio file is missing.
show-audition-mpv-end-error = mpv could not play the audio file. The audition stops
# The $cause and $stop_cause values contain the player errors.
show-audition-failed = Audition player failed: { $cause }
show-audition-failed-and-stop = Audition player failed: { $cause }. Audition could not stop its player: { $stop_cause }

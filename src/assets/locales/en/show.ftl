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

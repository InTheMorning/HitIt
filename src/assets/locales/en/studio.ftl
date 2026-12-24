## Studio connection
studio-connection-absent = Not connected to Studio.
studio-connection-present = Connected to Studio at { $host } as { $app_name }.
studio-connection-unsafe-key = The Studio key file is not safe. HitIt does not use it.

## Studio refusals and failures
studio-no-grant = Studio does not let HitIt manage { $feed } now. In Studio, open the feed, select Live Shows and allow HitIt again.
studio-draft-open = { $feed } has a draft in Studio. Write or discard the draft in Studio, then select Try again.
studio-item-live = "{ $title }" is live. End it before you delete it.
# The number 20 is the Studio limit for pending live items.
studio-too-many-pending = { $feed } has 20 live items that wait. Delete one, then select Try again.
studio-no-answer = HitIt could not reach Studio at { $host }. The live item did not change.
# Studio gives the refusal code and cause.
studio-other-refusal = Studio refused the change. { $code }: { $cause }
studio-grant-key-stale = Studio changed the access of HitIt. Select Try again.
studio-grant-vault-incomplete = Open the vault in Studio one time. Studio then completes the access of HitIt.
studio-signature-invalid = Studio did not accept the HitIt key. Studio removed the app, or the clock of this computer differs from Studio by more than 60 seconds. Correct the clock and select Try again. If that fails, connect again.
# The command is a shell command. Keep its text as supplied.
studio-unsafe-key-correction = The Studio key file is not safe. HitIt does not use it. { $path }. { $command }

studio-worker-unavailable = The Studio worker is not available. Open HitIt again.
studio-worker-stopped = The Studio worker stopped. Open HitIt again.
studio-configuration-open-failed = HitIt could not open the Studio configuration folder.

studio-key-check-failed = HitIt could not check the Studio key file.
studio-key-delete-failed = HitIt could not delete the Studio key file.
studio-connection-save-failed = HitIt could not save the connection to Studio.
studio-connection-read-failed = HitIt could not read the connection to Studio.

studio-relay-base-read-failed = HitIt could not read the relay base.
studio-relay-base-invalid = The relay base is invalid.
studio-relay-base-https-required = Studio requires an HTTPS relay base.

## Studio settings and pairing
studio-settings-connect = Connect to Studio…
studio-settings-reconnect = Connect Again…
studio-refresh = Refresh
studio-settings-disconnect = Disconnect…
studio-settings-no-feeds = HitIt cannot manage a feed yet. In Studio, open a feed, select the tab Live Shows, and select Let an App Manage Live Shows…
studio-settings-paired-next = Next: in Studio, let HitIt manage the live shows of a feed.
studio-pair-title = Connect to Studio
studio-pair-confirm = Connect
studio-pair-connecting = Connecting…
studio-disconnect-confirm = Disconnect
studio-request-running = HitIt is reading Studio or waiting for a request to finish.
studio-pair-steps = In Studio, open Connected apps and add an app. Copy the pairing text.
studio-reconnect-warning = HitIt makes a new Studio key. The old key stops when you remove the old app in Studio.
studio-disconnect-warning = Disconnect HitIt from Studio? HitIt deletes its Studio key. Studio keeps the app until you remove it there.
studio-disconnected = HitIt deleted its Studio key. Studio keeps the app until you remove it there. In Studio, open Connected apps.
# The time is the recorded time of the feed list read.
studio-settings-feeds-read-at = Studio feed list read at { $time }.
studio-pair-text = Pairing text
studio-pair-text-required = Add the pairing text.
# Studio gives the live value address.
studio-settings-feed-line = { $feed } — { $origin }
# Show the key file path on the first line. Show the shell command on the next line.
studio-settings-key-correction = { $path }
    { $command }

## Studio Show panel and live items
studio-item-prepare-open = Prepare Live Item…
studio-item-edit-open = Edit…
studio-item-start-open = Start in Studio…
studio-item-end-open = End in Studio…
studio-item-delete-open = Delete…
studio-items-open = All Live Items…
studio-item-start-confirm = Start in Studio
studio-item-end-confirm = End in Studio
studio-item-delete-confirm = Delete
studio-show-information = Show information
studio-show-feed = Show feed
studio-item-heading = Live item
studio-items-title = All Live Items
studio-information-not-sent = Not sent
studio-information-ready = Ready
studio-information-not-ready = Not ready
studio-item-state-pending = Pending
studio-item-state-live = Live
studio-item-state-ended = Ended
studio-item-start-unknown = Start time not available
studio-item-event-mismatch = Not for this event
studio-show-feed-none = None
studio-items-unread = Live item list not read yet.
studio-replace-no-matches = No pending or live item had the old live values.
studio-request-complete = Studio completed the request.
studio-show-feed-accessible = Show feed: { $feed }
studio-show-feed-ungranted = Studio does not let HitIt manage { $feed } now.
# The time is the recorded time of the live item list read.
studio-items-read-at = Studio live item list read at { $time }.
studio-item-delete-warning = Delete the live item "{ $title }" from { $feed }? Studio deletes it from the feed. You cannot undo this.

## Studio reports
# These titles identify the operation in the report when there is no item title.
studio-items-report-title = Live item list
studio-replace-report-title = Live items of the replaced event
# The command gives the error.
studio-show-feed-store-failed = HitIt could not store the show feed: { $error }
studio-event-registry-open-failed = HitIt could not open the event registry.
studio-event-registry-event-missing = The event is no longer in the registry.
# Keep $time first. The Inbox checks for the recorded time there.
# The outcome is a complete sentence or a Studio refusal.
studio-report = { $time }: { $feed } — { $title }. { $action ->
        [start] Start in Studio
        [end] End in Studio
        [start-from-dialog] Start in Studio…
        [end-from-dialog] End in Studio…
        [delete] Delete…
        [refresh] Refresh
        [replace] Replace
        [save] Save
        [save-pending] Save pending live item
       *[set-live-value] Set live value
    }: { $outcome }

## Studio live item form
studio-edit-announcement = Studio announces each change to podcast apps.
studio-edit-payments = Payments
studio-edit-feed-payments = Feed payments
studio-edit-show-payments = Payments for this show
studio-edit-payment-explanation = Listeners pay these recipients while the show is live.
studio-song-part = Song part
studio-song-part-unit = %
studio-song-part-explanation = Each boost pays the show fees first. The song gets this part of the rest. The recipients above get the remainder.
studio-song-part-error = Use a whole number from 0 to 100.
studio-edit-add-recipient = Add recipient
studio-edit-remove-recipient = Remove recipient
studio-edit-subject-changed = The event or show feed changed. Open the edit sheet again.
studio-form-title = Title
studio-form-title-required = Add the title.
studio-form-description = Description
studio-form-image = Image address
studio-form-start = Start
studio-form-start-time-required = Add the start time.
studio-form-end = End
studio-form-stream-address = Stream address
studio-form-stream-address-required = Add the stream address.
studio-form-stream-type = Stream type
studio-form-content-link-address = Content link address
studio-form-content-link-text = Content link text
studio-form-recipient-name = Name
studio-form-recipient-address = Lightning address or node key
studio-form-recipient-address-required = Add the recipient address.
studio-form-recipient-split = Split
studio-form-recipient-split-required = Add the recipient split.
studio-form-start-date = Start date
studio-form-start-date-required = Add the start date.
studio-form-start-time = Start time
studio-form-end-date = End date
studio-form-end-time = End time
studio-form-end-after-start = The end must be after the start.
studio-form-start-day-before = Day before
studio-form-start-earlier = 15 min earlier
studio-form-start-later = 15 min later
studio-form-start-next-day = Next day
studio-form-end-shorter = 15 min shorter
studio-form-end-longer = 15 min longer
studio-form-end-add = Add end time
studio-form-recipient-address-invalid = Use a lightning address (name@host) or a node key (66 hexadecimal characters).
studio-form-edit-title = Edit Live Item
studio-form-prepare-title = Prepare Live Item
studio-form-saving = Saving…
studio-form-waiting = Waiting for Studio…
studio-form-save = Save
studio-form-lightning-route-required = Use a Lightning lnaddress or node recipient.
studio-form-recipient-split-invalid = Add a valid split for each recipient.
studio-form-lightning-payments-required = Use Lightning payments for this show.
studio-form-lightning-recipient-required = Add a Lightning recipient.
studio-form-end-none = No end time
# The percent is the remaining share for the show recipients.
studio-song-part-remainder = Show recipients get { $percent } %
studio-form-date-example = Use a date such as { $example }.
studio-form-time-example = Use a time such as { $example }.
# The end is the date and time. The hours and minutes give the length of the show.
studio-form-end-with-duration = { $end } ({ $hours } h { $minutes } min)
# Keep the supplied protocol name and URI.
studio-form-live-value-line = { $protocol }: { $uri }
# The share text gives the recipient payment share. The address can be empty.
studio-form-recipient-summary = { $share } · { $address }

## Studio song part and publisher reports
# The command or service gives each error value.
# The feed value is its GUID. The instance value is the name of the show instance.
studio-song-part-read-failed = HitIt could not read the song part: { $error }
studio-song-part-database-read-failed = HitIt could not read the song part database.
studio-song-part-store-failed = HitIt could not store the song part for { $feed }: { $error }
studio-song-part-store-database-failed = HitIt could not store the song part for { $feed }: HitIt could not open the song part database.
studio-song-part-no-show-instance = No show instance plays this event. The show recipients get no part of a boost.

studio-publisher-host-selection-failed = HitIt could not select the publisher host: { $error }
studio-publisher-targets-read-failed = HitIt could not read the targets of { $instance }: { $error }

studio-publisher-host-unreachable = The publisher host of { $instance } cannot be reached.
studio-publisher-show-payments-unavailable = The publisher of { $instance } cannot pay show recipients. Update the publisher.
studio-publisher-command-failed = The publisher command for { $instance } could not run: { $error }
studio-publisher-show-payments-invalid = The show payments for { $instance } are not valid: { $error }

studio-publisher-show-payments-change-failed = The publisher of { $instance } could not change the show payments: { $error }
studio-publisher-show-payments-refused = The publisher of { $instance } refused the show payments: { $error }
studio-publisher-configuration-missing = { $instance } has no publisher configuration. Make the show instance again.
studio-publisher-show-payments-write-failed = The publisher of { $instance } could not write the show payments file: { $error }

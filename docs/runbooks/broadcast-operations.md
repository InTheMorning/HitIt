# Broadcast Operations

## Purpose

Use this runbook when you operate the ADR 0059 live payment chain. The app is a
control surface. The publisher, producer, encoder, and relay must continue to
run when the app is closed.

## Prerequisites

- An installed `hitit` binary.
- A configured `musicindex-live-publisher` instance.
- A producer such as `mixxx-now-playing`, or the opt-in `mpv` drop-file
  producer.
- A user `systemd` session for local service control.
- SSH access for each configured remote host.
- `butt` installed when the Stream section controls the encoder.

## Create An Event

1. Open Show, then Live Metadata. The Event row shows the selected event.
2. Select `Create` when no event is selected. The app registers and checks the new event.
3. If the check fails, select `Retry check`. The app checks the same event and keeps its token file.
4. If the event is Dead, select `Replace`. The app registers and checks a new event.
5. To remove the replaced registry entry, run `hitit broadcast events forget EVENT_ID`.
   The app removes the entry. Attach the new event after the check.

The terminal equivalent is:

```bash
hitit broadcast events create --json --label "show-name"
```

The JSON output includes an `event_id` and a `token_path`. It does not print the
token text. Confirm the registry row when needed:

```bash
hitit broadcast events list --json
hitit broadcast events check EVENT_ID --json
```

## Publish The RSS Live Tag

Listener apps find a live event only through the `podcast:liveValue` tags in the
RSS feed of the show. The `uri` of each tag names the relay that holds the event. Use Copy feed tag
in the Event row of Live Metadata. It copies two tags. For an event reserved by another tool, write the tags by hand.
The app cannot copy a tag when the stored endpoint gives no URI. Write the tags by hand in this form and in this order:

```xml
<podcast:liveValue uri="https://api.musicindex.org/event?event_id=EVENT_ID" protocol="socket.io"/>
<podcast:liveValue uri="https://api.musicindex.org/v1/liveitems/EVENT_ID" protocol="musicindex"/>
```

Keep the Socket.IO tag first. A listener app uses the first tag that it can read.

The host is the relay endpoint of the event, without its path. For an event in the app registry,
find the endpoint in the `endpoint` field of `hitit broadcast events list --json`. For an event
reserved by another tool, use the relay address of that reservation. Keep the scheme and
the port of the endpoint. Replace `EVENT_ID` with the event identifier.

The local chain can report success without this tag. In that case the publisher
sends payloads to the relay, but listener apps do not discover the event and no
listener receives anything.

## Back Up The Token File

The relay returns the broadcaster token one time. Nobody can replace it. If the
file is lost, create a new event and update the RSS tag.

The default token folder is `~/.config/hitit/broadcast/tokens`.
A database backup does not contain token files.
Back up the token path from the event output:

```bash
install -m 700 -d "$HOME/.config/hitit/broadcast/token-backups"
cp -p TOKEN_PATH "$HOME/.config/hitit/broadcast/token-backups/"
```

For a remote publisher, copy the token file to the same path on the remote host,
or attach the target to a token path that already exists on that host. Do not
send token text as a command argument.

## Attach A Publisher Target

1. Open Show, then Live Metadata. The Event row shows the selected event.
2. Select `Attach`. The app attaches the event to the publisher target and reports the result.
3. Select `Detach` to remove the event from the target. The app reports the result.

For terminal use, read the target list:

```bash
hitit broadcast targets list --json
```

Attach the selected event to a publisher target:

```bash
hitit broadcast targets attach EVENT_ID --instance SHOW_INSTANCE --target default
```

Replace `SHOW_INSTANCE` with the name of the show instance.
The attach command runs the publisher `target add --replace` command and then
restarts the publisher unit. This app does not write the publisher configuration
file directly.

## Start And Stop Local Services

1. Open Show, then Live Metadata. The Producer and Relay sender rows show their states.
2. Select `Start` or `Stop` on the service row. The row shows the result.
3. If a service reaches its start limit, select `Reset` on that row. The app reports the result.
4. Select `Logs` on the service row to read its log.

The equivalent terminal commands are:

```bash
systemctl --user start mixxx-now-playing.service
systemctl --user start musicindex-live-publisher@mixxx.service
systemctl --user stop musicindex-live-publisher@mixxx.service
systemctl --user stop mixxx-now-playing.service
```

Replace `mixxx` with the configured publisher instance name.

## Start And Stop Remote Services

A remote host must be configured in `~/.config/hitit/config.toml` and must accept
non-interactive SSH. Settings, Diagnostics, Configuration can repair these values.
For example, set the selected host and its SSH destination:

```toml
[broadcast]
selected_host = "Studio"

[[broadcast.hosts]]
name = "Studio"
transport = "ssh"
destination = "studio-box"
instance_name = "remote-mixxx"
```

Use the Live Metadata service controls as described above. Read the remote unit status:

```bash
ssh HOST systemctl --user show musicindex-live-publisher@mixxx.service --property=LoadState,ActiveState,SubState,Result
```

Start and stop the remote publisher:

```bash
ssh HOST systemctl --user start musicindex-live-publisher@mixxx.service
ssh HOST systemctl --user stop musicindex-live-publisher@mixxx.service
```

The Show surface reports an unreachable SSH host as host reachability, not as a
failed service.

## Read Logs For A Failed Unit

Open Show, Live Metadata, and select `Logs` on the Producer or Relay sender row.
The log panel opens. Or read the journal from a terminal:

```bash
journalctl --user -u musicindex-live-publisher@mixxx.service -n 50 --no-pager
```

For a remote host:

```bash
ssh HOST journalctl --user -u musicindex-live-publisher@mixxx.service -n 50 --no-pager
```

If the unit reports `Result=start-limit-hit`, reset the failed state before you
start it again:

```bash
systemctl --user reset-failed musicindex-live-publisher@mixxx.service
systemctl --user start musicindex-live-publisher@mixxx.service
```

## Recover After Relay Restart Or Event Expiry

The relay stores live events in memory and removes idle events. A relay restart
or idle expiry makes the event dead.

1. Open Show, Live Metadata. The Event row shows the Dead event.
2. Select `Replace`. The app creates and checks a new event.
3. Back up the new token file. The database does not contain the token file.
4. Select `Copy feed tag`. The clipboard holds the two tags for the new event.
5. Update the two tags in the RSS feed, publish the feed, and send the feed announcement.
6. Select `Attach`. The app attaches the new event and reports the result.
7. If a service is stopped or reports an error, use its `Start` or `Reset` control.
   The service row shows the result.

The old event cannot be recovered. A listener must discover the new event
identifier from the updated feed.

## Stream

Configure the encoder in `~/.config/hitit/config.toml`:

```toml
[broadcast.encoder]
binary_path = "butt"
default_server_name = "my-server"
address = "127.0.0.1"
port = 1256
```

Omit `default_server_name` to use the server selected in butt.

1. Open Show, then Stream. The card shows the encoder status.
2. Select `Connect`. The card reports the connection status.
3. Select `Disconnect` to stop the stream. The card reports the result.

## For Developers

### References

- [ADR 0059](../adr/archive/0059-broadcast-control-surface.md)
- [Broadcast chain architecture](../architecture/broadcast-chain.md)
- [ADR 0059 implementation review](../reviews/adr-0059-implementation-review.md)

### Verify The Event Recovery Interface

The [task 016 visual walkthrough](broadcast-event-recovery-check.md) supplies
an isolated relay and service fixture for failed initial checks, retry, and
dead-event replacement. It includes cleanup and does not use production units.

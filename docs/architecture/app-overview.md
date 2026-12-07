# App Overview

HitIt is a desktop app for music curation and show production.
It uses MusicIndex, RSS feeds and a local library.
It keeps source metadata apart from embedded tags.

## Main Tabs

### Music

The Music tab has a sidebar with Search, Releases, Artists, My playlists,
Public playlists and Live. Show, Inbox and Settings follow below a line.

- Releases and Artists have the scope `In Library` for the managed library.
- Lets you open album and track inspectors.
- Can compare local files against RSS-derived metadata.
- Can run MusicBrainz lookups against downloaded files.
- `Check all feeds`, at the bottom of the sidebar, checks subscribed feeds for
  newer MusicIndex updates and applies tag refreshes.

The audio cache holds the files of removed tracks. `Settings`, `Library`,
`Audio cache`, `Cached files` lists them.

### Index Browsing

The toolbar search finds artists, releases and tracks in MusicIndex and the library.
Open an item to see its details. Use `Download Release` or `Download Track`
to add music to the library.

### Show

The Show page has the `Source`, `Live Metadata` and `Stream` cards.
The `Cuelist` panel holds the show entries.
See [Broadcast operations](../runbooks/broadcast-operations.md) to prepare and run a show.

### Settings

Settings has four tabs:

- `General`: `Appearance` has `UI scale` and `Theme`.
  `Defaults` has `Default values` and `Use Defaults…`.
- `Audio`: `Show player` has `Show player`, `mpv status` and `Test sound`.
- `Library`: `Music Index` has `Music Index endpoint` (`musicindex_endpoint`).
  `Files` has `Music directory` (`music_dir`) and `Audio converter` (`flac_path`).
  `Audio cache` has `Cached files`.
- `Diagnostics`: the version line has `Copy`.
  The pages are `Database`, `Configuration`, `Background tools` and `App session`.

`Save` writes the applicable settings to `config.toml`.
Appearance changes apply immediately.

## Command Line

Use `hitit` with no arguments to start the app. Use `hitit help` for all commands.

## Runtime Dependencies

The current app expects:

- network access to the configured MusicIndex endpoint
- network access to RSS feed URLs for subscription and RSS-side enrichment
- optional network access to MusicBrainz and Cover Art Archive when using MusicBrainz lookup
- local filesystem access to the configured music directory and SQLite database path

## First Run

If you used `v4vmm`, HitIt moves each configuration or data folder if its HitIt folder is missing. If the move fails, the app stops and reports the affected paths.

On startup, HitIt creates its configuration if necessary and checks the required resources.
If a core check fails, `App needs attention before it can open` appears.
Correct the reported problem and select `Check again`. When the checks pass,
select `Open app`.

On a first start with a new configuration, `Set up sound` opens.
Select `Speakers of this computer (mpv)` to turn on sound, then select `Continue`.
Install `mpv` first. `No sound` is for tests and cannot start a show.

Default Linux-style paths:

- config: `~/.config/hitit/config.toml`
- database: `~/.local/share/hitit/hitit.sqlite`
- managed music root: `~/V4Vmusic`

## Audio Scope

The download layer can classify and normalize several enclosure types:

- MP3
- FLAC
- M4A/MP4
- OGG Vorbis
- Opus
- WAV

The metadata workflows are narrower than the download layer:

- embedded tag read and write paths are currently ID3-focused
- WAV is detected for download purposes but is not treated as a taggable target
- the richest local compare and editing workflows are therefore best on MP3/ID3 files

## Broadcast

HitIt controls the stream encoder, but it does not encode audio.
The `musicindex-live-publisher` package sends live metadata to the relay.

## Current Non-Goals

- Live metadata sends to the relay from HitIt.
- Acoustic fingerprinting.
- Full embedded tag editing for each audio format.
- Audio routing and mixer control.
- Metadata inferred from filenames or guessed album structure.

## For developers

See the [broadcast chain](broadcast-chain.md) for its components and contracts.
[ADR 0113](../adr/0113-broadcast-control-surface.md) owns the broadcast control surface.

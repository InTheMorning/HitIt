# ADR 0130: The Node Address Gives The Service Bases

## Status

Accepted - 2026-12-21. The orchestrator session sent musicindex ADR 0157
(Accepted on 2026-12-21) with the request to apply it in HitIt. The
orchestrator selected option A on 2026-12-21: the commit waits until the file
`https://musicindex.org/.well-known/musicindex.json` gives
`"index": "https://api.musicindex.org"`.

- Bar: crosses repositories, because musicindex ADR 0157 binds musicindex-lib,
  Rainbrook, Rainbrook for Android and HitIt. An agent can also make the
  opposite choice by mistake: on 2026-12-21 HitIt had the fixed index host
  `https://api.musicindex.org` in five source files.
- Supersedes: [ADR 0010](archive/0010-musicindex-endpoint-setting.md),
  Configurable MusicIndex endpoint.
- Changes: [ADR 0118](0118-settings-has-a-tab-row-and-one-save-bar.md)
  Decisions 7, 10 and 11. The row "Music Index endpoint" is the row "Node
  address" with the override rows below it. The overrides are settings of
  the draft. A node check is a cause for Save to be off.
- Changes: [ADR 0120](0120-a-required-field-has-a-red-mark.md) Decisions 2
  and 6. The required field of Settings, group Library, is "Node address", and
  its error line is "Add the node address." The overrides are optional
  fields.
- Applies: musicindex ADR 0157 R-NODE-1 to R-NODE-8.
- Changed by: musicindex ADR 0157 R-NODE-4 item 1, R-NODE-7 item 5 and R-NODE-8 item 2, with musicindex-lib `9f5c964` - 2026-12-21, in Decisions 2 and 3. The orchestrator session sent this change on 2026-12-21. The crate gives the field `relay` and the relay override. HitIt has the setting "Relay override", and the relay base is the override, then the field `relay`, then the index base. [Task 002](../tasks/adr-0130-task-002-the-relay-base.md) applies it.
- Changed by: musicindex ADR 0157 R-NODE-4 items 1 and 5 (musicindex commit `011b0ba`) - 2026-12-24, in Decisions 1, 2, 3 and 5. The orchestrator session relayed this operator choice. HitIt has no override setting for the lyrics index, because no lyrics index is in service.
- Uses: the crate `musicindex-node` of musicindex-lib (`1e3209f`):
  `check_base`, `service_list_url`, `node_services`, `ListResponse`,
  `Overrides`, `Services` and `DEFAULT_NODE`.

Terms. These terms are from musicindex ADR 0157: **node**, **node address**,
**service**, **base**, **service list**, **override** and **private address**.
This record adds one project term:

- The **stored bases** are the last good bases of the node, in the file
  `node-services.json` in the data folder of HitIt.

## Context

ADR 0010 gave the setting `musicindex_endpoint`. Its value was the index base,
and its default was `https://api.musicindex.org`. A value with no scheme got
`https://`. Each index client, the provider identity of each stored
observation, the event registry of Show and the CLI took this value.

musicindex ADR 0157 replaces the index base with one node address. The node
gives its bases in a service list. A person can give an override for each
service.

On 2026-12-21 the orchestrator and this session recorded these facts:

- The node `https://musicindex.org` gave 404 for its service list. So R-NODE-3
  makes `https://musicindex.org` the index base. The index routes, also
  `/v1/live-items`, give 200 there. The relay routes `/v1/liveitems` and
  `/socket.io/` give 404 there.
- HitIt uses the index base as its relay base in `BroadcastRegistry` (Create
  and the event check) and in the CLI commands `hitit event` and
  `hitit liveitem`.
- HitIt stores the index base as the provider identity in
  `metadata_providers`. Library album hydration looks up the earlier
  observations by this identity.

## Decision

### 1. The setting is the node address

1. The setting "Music Index endpoint" is now "Node address". The config key
   stays `musicindex_endpoint`, so an existing `config.toml` keeps loading.
   Its value is the node address.
2. The default is `musicindex_node::DEFAULT_NODE`.
3. `musicindex_node::check_base` is the only check of a node address and of an
   override (R-NODE-5 item 1). HitIt adds no scheme, and has no address check
   of its own. A stored value that fails the check is a field error of the
   configuration repair, as before.
4. An old value that holds an index base stays valid. When that host gives
   404 for the service list, the value is the index base (R-NODE-3).

### 2. The overrides

1. The config keys `musicindex_index_override`,
   `musicindex_image_cache_override` and `musicindex_relay_override` hold the
   overrides. Each key is optional. An empty value is no override, and Save
   removes its key (R-NODE-4 item 4).
2. The Settings rows "Index override", "Image cache override" and "Relay
   override" are below "Node address", in the section
   Music Index of the group Library (R-NODE-7 items 2 and 5). "Relay
   override" is the last row.
3. Situational: HitIt has no override for the lyrics index while no lyrics
   index is in service (musicindex ADR 0157 R-NODE-4 item 5). HitIt ignores
   the key `musicindex_lyrics_override` of an existing config file, with no
   error. It gives no lyrics override to `node_services`.

### 3. The code uses the resolved bases

1. `musicindex_node::node_services` gives the bases from the node address, the
   list response and the overrides. HitIt sends the list request with the
   document client of `src/http_client.rs`.
2. Each index client, the provider identity and each CLI command for the
   index take the resolved index base. No code takes the config value as a
   base.
3. HitIt has no client of the image cache or of the lyrics index yet. It
   keeps their bases in the stored bases for a later client.
4. `musicindex_node::node_services` also gives the relay base: the relay
   override, then the field `relay` of the service list, then the index base
   (R-NODE-8 item 2). HitIt does not choose among them. `BroadcastRegistry`
   takes the relay base for Create, and the CLI commands
   `hitit broadcast events` and `hitit liveitem` take it too. The event check
   keeps the base in `event.endpoint`. For the id of a stored event,
   `hitit liveitem latest` also uses `event.endpoint`. Studio pairing gives
   the origin of the relay base as the live value origin, because the event
   addresses are on that origin (R-NODE-7 and R-NODE-8). No index client
   takes the relay base.

### 4. The stored bases and the daily read

1. The file `node-services.json` holds the node address, the overrides, the
   bases and the time of the last good read, in UTC.
2. At start, HitIt uses the stored bases when their node address and their
   overrides are equal to the config. When the last good read is 24 hours old
   or older, a runtime actor reads the service list again (R-NODE-6 item 4). A
   good result replaces the bases in place. A failure or a bad list keeps the
   stored bases.
3. When no stored bases are equal to the config, HitIt reads the service list
   one time before the first index request. A good result writes the stored
   bases. When this read fails, the index base is the node address, the status
   bar gives the cause, and HitIt reads the list again at the next start.
4. The CLI uses the same stored bases and the same rules of items 2 and 3, but
   it reads the list in the command, with no actor.

### 5. A change of the node address or of an override

1. When the draft changes the node address or an override, Save starts the
   node check in a runtime actor (ADR 0040). The check reads the service
   list, gets the bases from `node_services`, then sends one request to
   `INDEX/v1/node/capabilities` (R-NODE-6 item 1).
2. While the check runs, Save is off, and the page bar says "Checking the
   node…".
3. A bad address, a bad list, a failed request or a capabilities answer that
   is not 200 stops the whole save. HitIt writes no config value. The fields
   get their saved values again, and the error line of the field gives the
   cause (R-NODE-6 item 2).
4. A good check writes the config and the stored bases. The new index base
   replaces the old base in place in each mounted view.
5. "Reset" is an action at the end of the row "Node address". It puts the
   default node address in the draft and makes each override empty
   (R-NODE-6 item 3). Save then makes the check of item 1. "Use Defaults" of
   ADR 0118 Decision 10 does the same for these settings.

### 6. The causes

musicindex ADR 0157 Open Point 2 gives no shared words. Until ADR 0085 gives
them, HitIt uses these words. `NODE`, `INDEX`, `SERVICE`, `STATUS` and
`DETAIL` are the values of the failed check.

| Cause | Error line |
| --- | --- |
| `AddressError::Scheme` | "The address must start with https://." |
| `AddressError::Form` | "This is not a valid web address." |
| `AddressError::NotPrivate` | "An http address must use a private IP address, for example http://192.168.1.20:8008." |
| A failed list request | "HitIt could not read the service list of NODE: DETAIL." |
| `ServiceListError::Json` | "The service list of NODE is not valid JSON." |
| `ServiceListError::Version` | "The service list of NODE does not have version 1." |
| `ServiceListError::MissingIndex` | "The service list of NODE has no index address." |
| `ServiceListError::Base` | "The service list of NODE has a SERVICE address that is not valid." |
| A failed capabilities request | "HitIt could not reach the index at INDEX: DETAIL." |
| A capabilities status that is not 200 | "The index at INDEX gave HTTP STATUS." |

An override cause shows on the row of that override. Each other cause shows on
the row "Node address".

### 7. No fixed host in the source

1. No source file under `src/` holds `api.musicindex.org`,
   `musicindex.org/v1` or `musicindex.org/art`, and no source file holds the
   text `"https://musicindex.org"`. The default comes from
   `musicindex_node::DEFAULT_NODE` (musicindex ADR 0157 Check 3).
2. A link to a page of the site, for example `https://musicindex.org/#feed=`,
   is not a base, and it stays (musicindex ADR 0085 R-LINK-1).
3. A `#[cfg(test)]` module and a test fixture can hold a host.
4. The guard `adr_0130_no_fixed_index_or_image_cache_host` in
   `tests/architecture_tests.rs` enforces items 1 to 3.

## Consequences

- A new index base gives a new provider identity in `metadata_providers`.
  Library album hydration then fetches each library feed again one time. The
  orchestrator delays the commit until the list gives
  `https://api.musicindex.org`, so the default node keeps the identity of
  today.
- An event row keeps the base that created it in `event.endpoint`. A change
  of the node address does not change the base of an existing event.
- A node whose index has no relay needs the field `relay` in its service list
  or a relay override before it can create an event.
- The agent display of AGENTS.md needs `musicindex.org` in `allowed_domains`,
  because the app reads the service list there.
- A value that has no scheme, for example `api.musicindex.org`, is not valid
  now. The configuration repair shows it.

## Open Points

- Studio keeps the live value origin from the time of pairing (Decision 3
  item 4). After a change of the relay base, and for a pairing from before
  2026-12-21, that origin is not the origin of the new event addresses.
  Studio then refuses those addresses until the user connects Studio again.
  HitIt gives no notice. The orchestrator recorded this limit on 2026-12-21.
  A notice needs a decision.

## Verification

Mechanical:

- The settings view model tests use a fake network. A bad list and a failed
  capabilities request keep the saved values and give the cause of Decision
  6. Reset gives the default node address and no override (musicindex ADR 0157
  Check 2).
- Tests of the service resolution use a fake network. The stored bases are
  used when they are equal to the config, a read after 24 hours replaces them,
  and a failed read keeps them (Decision 4).
- A settings view model test proves that there is no override for the lyrics
  index (musicindex ADR 0157 Check 2). A config test proves that HitIt ignores
  the old key.
- The guard of Decision 7.
- The case file of musicindex-lib covers the address check and
  `node_services` (musicindex ADR 0157 Check 1). HitIt does not copy it.

Visual, for the operator:

1. Settings, group Library, shows "Node address" with "Reset", and the three
   override rows below it.
2. A failed change shows a cause that a person can read, and the old value
   stays in the field (musicindex ADR 0157 visual check 2).

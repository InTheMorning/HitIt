# ADR 0121: Configuration And Startup Failure Recovery

## Status

Accepted - 2026-12-06.

- Accepted: 2026-12-06. This ADR restates each live rule of ADR 0066 with the same section names and the same invariant numbers. It applies the four changes that ADR 0066 recorded, and the presentation owner of 2026-09-18. This ADR changes no other rule.
- Supersedes: [ADR 0066](archive/0066-configuration-and-startup-failure-recovery.md), Configuration and startup failure recovery.
- Applies: musicindex ADR 0094 R-CONVERT-1. The crate `musicindex-convert` gives the WAV-to-FLAC conversion and the converter probe (section "Offer A Fix And Return To The Intended Action").
- Restates: the change of [ADR 0083](archive/0083-design-language.md) Decision 7 to ADR 0066. [ADR 0124](0124-the-design-language-follows-the-shared-rules.md) Decision 7 holds that change now. The reports item of the status bar opens the normal-shell notice (section "Optional Failures Stay Visible And Limit Dependent Actions").
- Restates: the change of [ADR 0063](0063-show-dashboard-layout.md#shared-log-frames-and-following) to ADR 0066. The shared log frame owns the typography, the scrolling and the following of the recovery and Settings reports (section "Ownership And Presentation"). ADR 0063 keeps its "Changes" line for ADR 0066.
- Restates: the change of [ADR 0067](archive/0067-platform-shortcut-modifiers.md) to ADR 0066. On Linux, the keyboard shortcuts of recovery and Settings use Ctrl. Guards enforce ADR 0067, and it is in the archive.
- Restates: the operator decision of 2026-09-18 in [ADR 0066 task 013](../tasks/archive/adr-0066-task-013-interrupted-upgrade-repair.md#presentation-correction--adr-0074). [ADR 0074](0074-repair-and-diagnostics-pages.md) owns the repair pages, the action placement, the typography and the report viewports.

## Context

ADR 0066 held these rules from 2026-09-10 to 2026-12-06. It had four "Changed by" lines, and the governance rules permit three. The limit check of `check_adr_links.py` found three lines. It does not count a line whose first ADR is in a different repository, such as the line for musicindex ADR 0094. Thus this ADR replaces ADR 0066.

- Each section and each invariant keeps its name or its number. A citation of "ADR 0066 Invariant 6" finds its rule in Invariant 6 of this ADR.
- A code comment, a test name or a task file name that cites ADR 0066 stays as it is. The 23 guards in `tests/architecture_tests.rs` keep the prefix `adr_0066_`.
- The status history of the ADR 0066 tasks is not restated. Each task file and the [phase plan](../plans/adr-0066-startup-recovery-phase-plan.md) keep their evidence.

A structurally incorrect `config.toml` caused a startup panic on 2026-09-07. Operators edit this file because Settings shows only some of its fields. A panic names an internal call. It gives a user who starts the app from the desktop no reliable recovery surface.

`run_app` in [bootstrap.rs](../../src/app/bootstrap.rs) had `expect` calls for each startup stage. These stages are directory creation, database setup, path repair, playback, the broadcast producer, the runtime and the window. Each failure needs a different explanation.

Three facts limit recovery:

- `open_db` makes the schema and applies the migrations. `repair_local_file_paths` updates rows and records the paths that it cannot resolve. Neither function puts all of its work in one transaction. Thus an error does not prove that the database did not change.
- `ConfiguredPlaybackDriver::from_config` prepares the runtime directory of mpv. It does not start mpv. [ADR 0021](0021-mpv-playback-driver.md) examines the binary only when playback needs it. A missing binary is not a failure of this constructor.
- An incorrect optional layout value already falls back with a warning (ADRs 0046 and 0051). A file that the app cannot read, or a TOML document that is not valid, is a different case.

## Decision

### The Minimum Is Configuration, Music Storage, And SQLite

An expected failure of the configuration, the file system, the database or a resource gives a typed result. It does not cause a panic. The normal app requires these items:

1. A TOML document that the app can read, with valid core settings: `music_dir` and `db_path`.
2. A usable music directory at the configured location.
3. A working SQLite database at the configured path, with the expected schema.

These capabilities are optional: MusicIndex, playback, the drop-file producer, publisher control, the relay, the encoder and the media conversion tools. When the settings of one of them are not valid, or it does not start, only the operations that use it stop. An external service that is down never stops the app from starting. The app does not need a successful network response to open.

When a core requirement fails and the desktop window system is available, the app shows a recovery surface. The surface names the failed operation, the path, the reason, the recovery action and the applicable correction tools. Normal library and show operations do not start until the core checks pass. Recovery is a startup surface, not a fourth app section. It shares the maintenance tools with Settings, and it does not need a healthy library database or the normal app runtime.

The `TopApp` wiring expresses each capability that is not available. It does not make that capability a product requirement. It does not use an empty database. It does not replace a configured player that failed with `Null` without a report. A Null driver that the operator selects, or that is the default, keeps its meaning of ADR 0021.

### Verify Storage Through Operations, Not Path Existence

For music storage, the app lists the configured directory. Then it makes, writes, reads back and removes a probe file with a unique name. This check never opens an existing music file. A failure names the operation and the path. When the removal of the probe file fails, the report gives the path that remains.

When an existing configuration names a music folder that is absent, the operator must correct the path or mount that storage. The app does not make a replacement folder that hides an absent mount. First-run setup can make the new default music folder.

For SQLite, a connection alone is not sufficient. The app verifies the expected schema, a database read and a bounded transactional write to the configured database. The write rolls back its probe changes. A write to a different in-memory or TEMP database does not verify this database. A failure stops normal startup, and it never permits a reset or a replacement. The database owners give the checks and a finite lock wait, and the task names the concrete mechanics.

These checks show that the resources are usable at that time. They do not certify each track, read all database pages or keep a drive mounted. The app reports each later operation failure. This decision does not change the first-run database creation or the schema migration policy.

### Configuration Reads Have One Snapshot And One Creation Policy

The app resolves the configuration path before it makes the parent directory. Thus a directory error can still name the intended file. Each startup attempt reads one document.

From those bytes, the app validates the core settings and decodes each optional setting independently, before it starts a resource. One incorrect optional block does not make the full `Config` fail. The CLI readers use the same parse policy. Each command requires only the settings that it uses, and it reports an error when one of those settings is not valid. This decision adds no TOML key and does not merge the workspace sections.

Startup and recovery never write an existing configuration automatically. An explicit correction follows the guarded save policy below. A read failure does not prove that the file is absent. These failures do not start the default creation:

- A permission error.
- UTF-8 or TOML that is not valid.
- An incorrect field value.
- A configuration symlink with no target.

Only an absent configuration path starts the first-run creation. The app publishes a complete, validated default document, and it does not replace an existing directory entry. When a different writer makes the file first, the app reads that file. When the creation fails, the app reports the failure. It does not continue with a configuration that is only in memory, and it does not keep a partial default document as if setup succeeded. When the app cannot remove a temporary creation file, it reports that path.

Only the first-run load can make the file. `save_app_settings`, `save_workspace_layout` and `save_workspace_layout_prefs` return an error when the current file is missing, cannot be read, is structurally not valid or has incorrect core settings. They do not make the defaults again. Dedicated recovery commands can correct the document explicitly. They are not usual automatic saves.

When optional settings are not valid, the app stops the automatic configuration saves and the unrelated configuration saves. The app must not write fallback values over the settings that the operator must repair. An explicit correction through the Settings field that owns a setting can save the corrected value. That save validates the core document and the corrected setting, keeps all unedited TOML values and continues to report each other optional error.

Settings and recovery give a focused editor for each affected setting. A raw document editor corrects a syntax error that stops the extraction of fields. The automatic saves start again only after a new read finds no optional validation error. Usual database edits do not need a configuration save. The merge of concurrent edits and serialization that keeps comments are separate work.

A missing optional setting keeps its documented default. An explicit `musicindex_endpoint` must be a string that `normalize_musicindex_endpoint` accepts. A value of the incorrect type stops the MusicIndex requests and names the setting to correct. It does not select the default server, and it does not stop startup. The validation of this URL needs no network request.

### Optional Failures Stay Visible And Limit Dependent Actions

The app keeps a typed availability for each capability and a collection of scoped issues. An incorrect configuration, a contact that the app did not try and a failed service observation are different facts. A valid URL does not prove that a server is reachable. The app does not show a service as healthy only because it constructed the adapter. A tool that the operator did not configure gives no failure notice only because it is optional. Its own surface can tell what setup makes it available.

| Optional setting or dependency | Operations that stop |
|---|---|
| `musicindex_endpoint` or a MusicIndex request | Only the operations that use MusicIndex. Local library work and the independent RSS operations stay available. |
| Playback settings or the driver setup | The built-in playback operations. Browsing and the external broadcast control stay available. |
| The broadcast host list or the selected host | The operations that need that publisher host. The independently valid encoder and local producer settings stay. |
| The drop-file directory or target | The built-in metadata file publication. Audio playback and the unrelated publisher operations stay available. |
| Encoder settings or the encoder command | Only the encoder operations. |
| `flac_path` or the conversion process | The conversion operations that need it. The download format policy stays. The app does not use a different configured executable without a report. |
| A theme, scale or layout value | The app uses the documented presentation default and reports the incorrect setting. It does not write the setting automatically. |
| The shared background runtime | Each operation that needs that runtime. The shell, the reports and the actions that do not need it stay available. The blocked work does not run on the UI thread. |

An incorrect optional table stops each capability that needs it. An incorrect independent field in a table that the app can read does not stop the valid fields near it. Each command and query boundary uses the same typed availability, and the task records the inventory of these dependencies at both boundaries. Toolbar and keyboard dispatch use the same availability as the buttons. No command can go around it because it expects that an adapter exists.

The normal app shows a short notice when tools are not available. The reports item of the status bar opens that notice (ADR 0101 Decision 7). The notice has a route to the full issue list in Settings. Show also gives the issue in the status of the affected item. The list names the tool, the failure, the limit that results and the recovery action.

An issue stays visible until the operator corrects it, or until a real successful observation replaces it. An issue is not only on stderr or in a temporary toast. Two failures do not write over one shared status string.

The normal-shell notice has a bounded viewport that scrolls, a summary of the counts and an explicit route to Background tools in Settings. Repeated issue explanations do not use the height of the content area. The full subjects, the repair actions and the retained original actions stay reachable in the notice and in Settings.

### Offer A Fix And Return To The Intended Action

A dependency that is not available does not leave a disabled control as the only route. The feature stays visible, and the app shows an enabled, typed repair action. Examples are **Configure converter**, **Choose folder**, **Check again** and **Database tools**. A blocked primary action can open that repair flow, but it does not send the unsafe operation. The view model owns the limit and the repair intent. Keyboard entry follows the same flow.

The repair action opens the applicable Settings tool directly. It keeps the identity and the inputs of the original operation. The operator corrects the problem, the app verifies it with a new observation, and the operator selects **Retry**. An explicit **Save and retry** can do these steps together.

A setting save alone never repeats a download, a publisher change or a different user action without a report. At retry time, the app validates the availability and the subject of the operation again. Thus a changed selection cannot act on the incorrect track or event.

For a WAV conversion failure, the app names the track and the converter operation that failed. It offers converter setup: the operator can select the FLAC executable, test it or get the installation steps for the platform. After setup, the app examines the converter again and retries the failed work of that track. The operator does not find the track again.

Installation is an explicit operator action. A status check never installs a package. The app keeps the downloaded input during the repair when that input is available. It validates the input before it uses it again, removes the failed output and makes no second library entry. When the app cannot use the input again, the retry tells the operator that it downloads the track again. The current artifact validation rules continue to apply.

The crate `musicindex-convert` gives the conversion and the converter probe. Musicindex ADR 0094 R-CONVERT-1 owns the conversion rules, with the ffmpeg fallback. [`track_compare`](../../src/track_compare.rs) can record a conversion warning, and the full download does not fail. The report gives the real result. It does not say that each WAV download needs FLAC, or that a usable fallback failed. An explicit verification or retry makes a new probe and refreshes each dependent availability.

The same correction and retry pattern applies to service configuration and connection errors. The current service check and start actions stay available when their own requirements permit them. The app does not restart an external service without a report. It does not block unrelated work during the repair of one tool.

### Settings And Core Recovery Share Repair Tools

Recovery offers the applicable tools and **Check again**, **Copy report** and **Quit**. The selection of a file or a text edit does not save and does not start the startup again. A configuration correction validates the proposed document and keeps the original as a backup with a different name. It replaces the document only after an explicit save. When the document changed after the edit started, the app reports the conflict and does not write over it. A file that the app cannot read has no invented contents to edit.

A folder or path tool shows the current location and tests a proposed location before it saves it. A different location does not move music files without a report and does not make an empty replacement database.

**Check again** does new core checks. It does not apply the migrations or the path repair again as a hidden side effect, and it discards old prepared resources. After the checks pass, an explicit **Open app** completes the preparation and starts normal operation one time. Schema repair is a separate named action below.

In a healthy app, the correction of an optional capability starts only that capability again. It does not run the full bootstrap again. When core maintenance must restart the session, the app manages the change and keeps its report. The operator does not close the app and start it again.

The database tools are available in Settings and when a core database check fails. Their commands do not need `TopApp` to hold an open connection:

| Tool | Contract |
|---|---|
| **Check database** | Examine the selected database and do not run the `open_db` migrations or the path repair. Report the access, the integrity and the schema compatibility separately, with a named next action. |
| **Back up database** | Make a consistent SQLite snapshot at a selected destination, with the committed data that is still in WAL. Validate the saved snapshot and report it. Do not copy only the main file of a live database. The UI tells that this backup has the database records, not the music files or the broadcaster token files. |
| **Preserve database files** | When the app cannot open a database for a valid snapshot, offer a copy of the original file and its journals after the writers stop. Label it a preservation copy, not a verified backup for a restore. When the app cannot get safe access, report that limit and keep the original. |
| **Restore database** | Validate a selected backup and its schema compatibility in a separate candidate before the active database changes. Tell which database the restore replaces, and get an explicit restore action. Stop the dependent work, close the connections and keep the current database and journals before you install the validated candidate. On failure, keep the original and report the recovery paths. Open and verify the database before the work starts again. Never replace a database below live connections. |
| **Repair interrupted upgrade** | Find a supported incomplete schema upgrade and offer its named, tested migration recipe after a preservation backup. Do the work on a candidate copy, validate it and apply it through the same controlled replacement path as Restore. Report what changed. Damage of an unknown type does not show that the migrations can repair it again. An unsupported case offers preservation and restore, and the app does not guess. |

The upgrade repair is a migration under [ADR 0016](archive/0016-schema-migration-discipline.md). It uses the same registry and the same execution and version-recording path as normal startup: `MIGRATIONS`, `migrate_schema` and `record_migration` in `src/db.rs`. A run on a candidate changes the destination connection, not the schema authority. The installed candidate keeps its migration records. A registry of SQL only for repair, or an independent version marker, is not permitted. A new corrective schema change gets a new migration in that registry.

Proof covers the new, the migrated and the interrupted upgrade paths, with the same version records and safe handling of partly applied work.

A replacement needs exclusive maintenance access. When a different process or an operation that runs stops safe access, the app reports it and offers a new check. The app does not expect that the closure of one connection stopped all writers.

No general repair button deletes rows, drops tables or replaces the database with an empty database to make the checks pass. A repair recipe names the condition that it corrects, keeps a copy for a rollback and records its result. Salvage of damage that no supported recipe covers needs a separate decision. This ADR does not promise the automatic recovery of each damaged database.

Maintenance commands use an independent, bounded background execution path. The presentation and application boundary owns this path, and the backend owners do the file and SQL work. The commands stay available when the normal runtime cannot start. They never do blocking repair work in a renderer. When this execution path also cannot start, the app keeps the report and the actions that need no I/O.

### Configuration Editor Disclosure

Settings and recovery show the same Close editor action near the repair heading. Close hides the edit controls for this app window. It keeps the draft, the selected field, the source revision, the input entity and the repair report, and the report stays visible.

Reopen editor shows the kept editor again and does not read the file again. Reload file stays the explicit action that discards the draft and reads a new revision. Close does not save and does not discard edits.

The correction view model owns the disclosure state and the typed action availability. The shared correction composite puts the controls in position. Close and Reopen stay available while work runs, and while core actions suspend the editor. They do not cancel, repeat or invalidate admitted work. When that work completes, it does not open a closed editor. The app does not keep a draft after it quits.

An Escape that the input does not use moves the focus to Close editor. The editor stays open, and the draft, the selected field and the repair report do not change. Enter or Space on the focused Close editor button closes the editor. The input first uses its own Escape action for menus and text composition, and the editor gets the Escape only when it bubbles. No global key binding replaces the input editing or a different Escape behavior. While the input has the focus, Enter and Tab stay text editing keys, and visible help tells the two steps.

Close and Reopen are explicit typed intents. A second Close cannot open the editor. The shared presenter keeps a focus handle for the disclosure control, and the Button primitive accepts that handle. Close moves the focus to Reopen editor. A hidden input must not keep the keyboard focus. On Linux, the keyboard shortcuts of recovery and Settings use Ctrl (ADR 0067).

### Failure Policy By Startup Stage

A failure of the core configuration, the music storage or SQLite starts recovery. An optional preparation failure stays a scoped issue. When no window is available, the app writes to stderr and exits with a failure status. A failure to activate an existing window does not stop the app. A closed window ends the startup. An expected failure is not a violation of a programmer invariant.

An error from `repair_local_file_paths` does not prove a rollback. The app examines the core resources again. When they are still usable, the app keeps the independently validated bindings available and contains the legacy bindings that are not validated. When the core resources are not usable, the app starts recovery. The skip contracts of [ADR 0064](archive/0064-local-file-addressing.md) stay: `NothingResolved` alone is not a core failure, and `MusicFolderMissing` means that the required storage is not available.

The [stage inventory of ADR 0066 task 002](../tasks/archive/adr-0066-task-002-core-checks-and-startup-reports.md#startup-stage-inventory) gives each bootstrap boundary to its task. That task owns the procedures and the failure injection checks. No constructor adds to the minimum requirements.

The programmer invariants stay explicit. Examples are a parent of the resolved configuration path, the fixed ApplicationServices wiring and unique workspace frame identifiers. The app does not catch a random panic and label it as an operator configuration error. This decision does not promise recovery from an abort in the window system library.

### Recovery Reports Explain The Failure And The Next Action

A report has the real UTC observation time, a typed failed stage and the known file or resource. It also has a short cause, the result and a recovery instruction. The view model owns these words and the typed actions. The technical details come after the explanation, and the operator can copy them.

This ADR applies the recorded UTC time of the [ADR 0063 event reports](0063-show-dashboard-layout.md#event-diagnostics-reuses-the-bottom-pane) to the startup and maintenance reports. The [cross-repository timestamp contract](../plans/broadcast-chain-delivery-order.md#consistent-utc-log-timestamps) must keep those instants and the explicit UTC. That contract owns the common precision, the emitter and adapter corrections and the local time display. This decision does not say that upstream logs obey it already.

For example, a parse report reads:

```text
App could not parse its configuration.
File: /home/operator/.config/v4vmm/config.toml
TOML error at line 12, column 4: expected an equals sign.
App did not change this file. Library and show operations have not started.
Open the configuration editor to fix line 12, then choose Validate and save.
```

The real report has its recorded UTC time. The example does not invent an observation. A database error names the database operation and does not use the configuration words. No report promises that all startup work rolled back. The configuration bytes stay safe, but directory creation, schema work and completed path repair statements can occur before a later failure.

A report never contains raw TOML or token contents, on stderr or on the clipboard. The parser diagnostics keep the useful location and reason. They do not show a source excerpt, because it can contain credentials. The app removes credentials from URL details and does not show rejected configuration values in quotes. File paths and configuration key names stay as diagnostic subjects.

Each recovery and report action has a typed availability and an accessibility label. **Copy report** puts the complete safe report on the platform clipboard, with long paths and technical details. The GPUI clipboard write gives no result. Thus the app does not show a confirmed write or a write failure. The operator check examines the pasted text.

When the operator closes core recovery before the app opens, the exit status is a failure. After core recovery succeeds and the normal app opens, a later normal quit is not a failed startup. The same report goes to stderr. Nonfatal issues go to stderr and to the issue list in the app. An optional tool that is not available does not cause a failure exit status.

CLI commands keep their JSON success contracts. A configuration error that a command needs goes to stderr with the path and the recovery context, and the exit status is not zero. An incorrect optional setting that the command does not use does not make the command fail. First-run notices also go to stderr.

No recovery action offers **Continue anyway** or replaces a broken document with defaults. Check, correction and the start of normal operation are explicit operations with separate results. A new check does not mean that earlier startup work rolled back.

### Ownership And Presentation

These are the owners. Each task names the concrete files.

| Owner | Responsibility |
|---|---|
| `src/config.rs` | One snapshot. Separate core and optional validation. Safe first-run creation. Guarded saves, document validation, the preservation backup and explicit correction. No GPUI types. |
| `src/db.rs`, `src/library_path.rs` | SQLite checks, database backup, restore and the repair of a known upgrade. The current path repair and the validation of usable file bindings. Bootstrap does not copy their rules. A task can move the database maintenance into a backend module. |
| `src/startup.rs` | The core result with no renderer, the preparation result of each capability, scoped issues, music storage verification and safe diagnostic context. It calls the database and driver owners. |
| `src/view_models/startup.rs` | The core recovery and Settings maintenance models, the normal-app notice and issue list, typed repair, check, report and start actions, and the times. No transport errors or renderer types in the display contract. |
| `src/view_models`, `src/application`, `src/app/show.rs` | Typed action availability from the real dependencies, validated again at dispatch. Independent queries and actions stay. Tool failures show in the current feature status models. |
| `musicindex-convert` (musicindex ADR 0094), `src/track_compare.rs`, the download application and view model owners | New converter checks, true conversion results, the identity of an operation for recovery and a retry that makes no second copy. A task names the download and staging owners before it changes the retention. |
| `src/presentation` and the application maintenance commands | Bounded maintenance execution that does not need the failed normal runtime. Explicit stop and start of the session, and the retry of the original action. The backend owners keep the domain work. |
| `src/app/bootstrap.rs`, `src/main.rs`, `src/app.rs` and the affected child composition roots | Mount `TopApp` when the core checks pass, also when an optional preparation fails. Carry each resource that is not available explicitly. Do not call a constructor that needs a missing runtime or player. Wire the notice and the Settings issue list. Own the lifecycle, the stderr fallback and the exit result. |
| `src/ui/composites/startup_report.rs` and the shared maintenance form composites | The repair hierarchy of recovery and Settings, the notice, the editors and the responsive geometry. They use the shared button, text and scroll owners. App screens compose them and wire the callbacks. |
| `src/ui/tokens.rs`, `src/ui/control_styles.rs`, `src/ui/icons.rs`, `src/ui/theme_bridge.rs` | The current named typography, spacing, semantic colors, controls, icons and theme path. The recovery surface uses the Dark and Medium theme that bootstrap installs before it reads the configuration. The display of this surface needs no configuration write. |

[ADR 0074](0074-repair-and-diagnostics-pages.md) owns the repair pages, the action placement, the typography and the report viewports. The shared log frame of [ADR 0063](0063-show-dashboard-layout.md#shared-log-frames-and-following) owns the typography, the scrolling and the following of the recovery and Settings reports.

The failure subject and the recovery action stay visible. The normal-app notice is available also when the failed tool has no mounted page. The extended technical details are behind a disclosure, and long paths stay fully copyable. The actions stay reachable at narrow widths and with long diagnostics. A report is not a streaming log.

## Invariants

1. Normal startup requires a valid core configuration, verified music storage and verified SQLite. Optional tools and network responses are not more requirements. A working window system is necessary to show either surface.
2. An expected failure is a typed result. An optional failure limits the dependent actions and stays visible in the app. It never selects a different server, driver or storage location without a report.
3. Automatic startup and recovery do not change the bytes of an existing configuration. Incorrect optional settings stop the automatic configuration saves. Only an explicit correction can write such a document, and it keeps the unedited values and a separate copy of the original. Only the first-run load can make an absent configuration file.
4. One startup attempt reads one snapshot and validates the core and optional settings independently. After the TOML document parses, an incorrect optional field cannot become a core parse failure.
5. Failed core checks mount the repair tools with no normal library or show operations and no automatic configuration saves. Successful core checks permit startup with an explicit optional availability. A missing runtime cannot fall through to an implicit runtime constructor.
6. Storage probes do not change existing music files and do not keep database probe changes. A repair failure never permits a reset, a replacement, the use of an unsafe path or a claim of rollback. An explicit restore or repair keeps the original, validates a candidate and never replaces a live database below its connections. The binding preservation rules of ADR 0064 stay.
7. A report names the subject, the failure, the result, the recovery action and the real observation time. It does not contain tokens or excerpts with credentials.
8. A window system failure has a path to stderr and to a failure exit status. That path needs no window and no runtime of [ADR 0040](0040-async-vm-runtime.md).
9. A missing dependency that the operator can repair has an enabled path to correction and retry. A retry uses a new observation and validates its original subject again. A setting save alone cannot repeat a user operation.

## Verification Required For Implementation

The guards in `tests/architecture_tests.rs` keep their names with the prefix `adr_0066_`.

| Rule | Guards |
|---|---|
| Invariants 3 and 4: configuration creation, snapshot and saves | `adr_0066_config_creation_and_save_ownership`, `adr_0066_whole_config_adapter_callers_are_explicit` |
| Invariants 1, 5 and 7: core recovery and reports | `adr_0066_core_recovery_ownership`, `adr_0066_recorded_report_context`, `adr_0066_search_failure_report_stays_readable_and_vm_owned` |
| Invariant 5: the runtime | `adr_0066_missing_runtime_has_no_implicit_runner`, `adr_0066_runtime_retry_keeps_one_host_and_independent_reports` |
| Invariant 2: scoped optional failures | `adr_0066_optional_dependencies_are_scoped`, `adr_0066_normal_notice_uses_bounded_viewport_and_passive_settings_route` |
| Invariant 6: path repair and bindings | `adr_0066_repair_failure_preserves_bindings`, `adr_0066_partial_repair_keeps_committed_and_unvalidated_bindings` |
| Invariants 5 and 6: session drain and database maintenance | `adr_0066_core_maintenance_drains_the_session`, `adr_0066_database_checks_and_snapshots_have_one_owner`, `adr_0066_database_maintenance_requires_exclusive_access`, `adr_0066_restore_uses_validated_maintenance_install`, `adr_0066_upgrade_repair_uses_normal_migration_authority` |
| Invariants 3 to 6 and 9: configuration repair and the editor | `adr_0066_shared_guarded_config_repair`, `adr_0066_editor_escape_focuses_close_without_closing` |
| Invariant 9: repair and retry | `adr_0066_repair_routes_preserve_action_subject`, `adr_0066_recovery_controls_explain_effect_and_completion`, `adr_0066_converter_checks_are_refreshable`, `adr_0066_conversion_retry_uses_existing_materialization` |
| Invariant 8: the window | `adr_0066_window_manager_close_queues_quit` |

The [review checklist](../reviews/adr-0066-startup-recovery-review-checklist.md) gives each invariant and each transferred verification requirement to a named task. Each task owns its concrete tests, guard names, failure fixtures and operator visual checks. When a task is ready, its runnable gate goes in the task, in the delivery row and in [pending human checks](../pending-human-checks.md).

Mechanical proof covers these items:

- Core probes, configuration preservation and scoped dependencies.
- Safe reports, resource lifecycle, and explicit correction and retry.
- Consistent SQLite snapshots and the use of the one migration authority.

Human inspection covers these items:

- Readable recovery, and correction with no new start of the app.
- The repair of optional tools.
- The database tools in Settings and in core recovery.

The visual checks are in [startup-recovery-check.md](../runbooks/startup-recovery-check.md), and they stay regression checks.

## Follow-Up Work

On 2026-12-06, two ADR 0066 tasks are open:

- [Task 004](../tasks/adr-0066-task-004-optional-tool-isolation.md), optional tool isolation. Its operator checks and its fixture cleanup are open.
- [Task 014](../tasks/adr-0066-task-014-download-failures-and-dismissal.md), download failures and the dismissal of retained actions.

Each task keeps its file name and its number. Each task runs in its own session.

Deferred item 7 and the other configuration format changes wait until this decision is implemented and verified ([deferred work](../plans/deferred-architecture-work-index.md#priority-order)).

### Mechanism Retirement Owner

Each task removes the mechanism prose that copies its guards when those guards land. It records the real guard symbol and the verification artifact. The binding decisions and the invariants stay in this ADR. No unnamed final cleanup owns this work.

## Non-Goals

This decision does not rename configuration sections, move music or make an empty replacement database. It does not promise the salvage of random damage, change the download format policy or make the full repair history surface of ADR 0064. Log navigation, local time preferences and the cross-repository timestamp contract are separate work.

## Alternatives Considered

- **Start with defaults after an error.** Rejected. A later settings or layout save can replace the file that the operator tries to repair. A new default database can make the library look lost.
- **Replace only `load_config.expect` with a stderr error.** Rejected. Other startup failures still cause a panic, and a desktop start can hide stderr.
- **Require each configured tool to start.** Rejected after operator review. It makes optional tools a requirement for music curation.
- **Treat each semantic configuration error as a broken document.** Rejected. TOML that is not valid stops a reliable core parse. A bad field in a parsed optional block has a known, smaller result.
- **Open the normal app with no usable music storage or SQLite.** Rejected. The operator confirmed both as minimum requirements. An empty replacement database or a different music location is not a recovery action.
- **Only disable the affected controls, or tell the operator to start the app again.** Rejected after operator review. A missing optional tool leads to configuration, verification and retry from the original workflow. Core recovery also needs the repair tools.
- **Run the bootstrap again after each correction.** Rejected. Check again, optional start, database maintenance and Open app are separate operations with explicit resource owners.
- **Reset or restore a database automatically after a failure.** Rejected. A restore changes operator data. It needs a validated candidate, a copy of the original and an explicit operator action.
- **Keep ADR 0066 with a fourth "Changed by" line.** Rejected. The limit is three, and the musicindex ADR 0094 line is the fourth change.

## Consequences

An operator can find the cause of a failed desktop start and keep the file to repair. Mechanical tests with no GPUI can examine the same failure categories. First-run creation stays available, and the save paths have no unsafe default creation.

Startup still refuses the normal app when a required resource is not available. An optional failure keeps the independent work available and tells which tools it affects. A failed window system gets only a stderr report. Database work that completed before a later failure stays until an explicit restore or repair changes it. Storage verification does not make sure that the next operation succeeds, and damage that no recipe supports can still need external help.

## References

- [Deferred work, items 6 and 7](../plans/deferred-architecture-work-index.md#priority-order).
- [ADR 0130: The node address gives the service bases](0130-the-node-address-gives-the-service-bases.md). It supersedes ADR 0010.
- [ADR 0016: Schema migrations](archive/0016-schema-migration-discipline.md).
- [ADR 0021: Playback driver](0021-mpv-playback-driver.md).
- [ADR 0040: Runtime ownership](0040-async-vm-runtime.md).
- [ADR 0060: App sections](0060-workflow-surface-structure.md).
- [ADR 0061: Governance and shared UI ownership](0061-executable-governance.md).
- [ADR 0064: Local path repair](archive/0064-local-file-addressing.md).

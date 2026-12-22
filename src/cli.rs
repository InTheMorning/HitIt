//! Command-line integration surface for non-UI workflows.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use rusqlite::Connection;
use serde::Serialize;

use crate::application::commands::payment_routes::{
    RepairMissingPaymentRouteTags, RepairPaymentRoutesForTrack,
};
use crate::application::{ApplicationQueryService, CommandBus, CommandContext};
use crate::broadcast::publisher_targets::{self, PublisherTarget};
use crate::broadcast::registry::{BroadcastRegistry, TargetListRead};
use crate::playback_driver::ConfiguredPlaybackDriver;
use crate::{api, config, db, debug_contracts, playback};

/// The line of `hitit --version` (musicindex ADR 0083 R-VERSION-2).
#[must_use]
pub fn version_line() -> String {
    crate::build_values::info().version_line()
}

pub fn run(args: &[String]) -> Result<()> {
    let settings = &CliConfig::default();
    match args {
        [command] if command == "help" || command == "--help" || command == "-h" => {
            print_help();
            Ok(())
        }
        [command, rest @ ..] if command == "now-playing" => print_now_playing(settings, rest),
        [section, command, rest @ ..] if section == "liveitem" && command == "health" => {
            check_liveitem_health(settings, rest)
        }
        [section, command, ..] if section == "liveitem" && command == "create" => Err(anyhow!(
            "liveitem create is retired; use `hitit broadcast events create --json`"
        )),
        [section, command, event_id, rest @ ..] if section == "liveitem" && command == "latest" => {
            print_liveitem_latest(settings, event_id, rest)
        }
        [section, area, command, rest @ ..]
            if section == "broadcast" && area == "events" && command == "list" =>
        {
            print_broadcast_events(settings, rest)
        }
        [section, area, command, rest @ ..]
            if section == "broadcast" && area == "events" && command == "create" =>
        {
            create_broadcast_event(settings, rest)
        }
        [section, area, command, event_id, rest @ ..]
            if section == "broadcast" && area == "events" && command == "add-reserved" =>
        {
            add_reserved_broadcast_event(settings, event_id, rest)
        }
        [section, area, command, event_id, rest @ ..]
            if section == "broadcast" && area == "events" && command == "forget" =>
        {
            forget_broadcast_event(settings, event_id, rest)
        }
        [section, area, command, event_id, rest @ ..]
            if section == "broadcast" && area == "events" && command == "check" =>
        {
            check_broadcast_event(settings, event_id, rest)
        }
        [section, area, command, rest @ ..]
            if section == "broadcast" && area == "targets" && command == "list" =>
        {
            print_broadcast_targets(settings, rest)
        }
        [section, area, command, event_id, rest @ ..]
            if section == "broadcast" && area == "targets" && command == "attach" =>
        {
            attach_broadcast_target(settings, event_id, rest)
        }
        [section, command, rest @ ..] if section == "broadcast" && command == "readiness" => {
            print_broadcast_readiness(settings, rest)
        }
        [section, command, flag]
            if section == "broadcast" && command == "repair-routes" && flag == "--json" =>
        {
            repair_broadcast_routes(settings)
        }
        [section, command, track_id, flag]
            if section == "broadcast" && command == "repair-routes" && flag == "--json" =>
        {
            repair_broadcast_routes_for_track(settings, parse_i64("track id", track_id)?)
        }
        [section, command, flag]
            if section == "playlists" && command == "list" && flag == "--json" =>
        {
            print_playlists(settings)
        }
        [section, command, playlist_id, flag]
            if section == "playlist" && command == "tracks" && flag == "--json" =>
        {
            print_playlist_tracks(settings, parse_i64("playlist id", playlist_id)?)
        }
        [section, command, flag]
            if section == "library" && command == "tracks" && flag == "--json" =>
        {
            print_library_tracks(settings)
        }
        [section, command, flag]
            if section == "library" && command == "repair-paths" && flag == "--json" =>
        {
            repair_library_paths(settings)
        }
        [section, command, rest @ ..]
            if section == "library" && command == "retag-podcast-frames" =>
        {
            retag_podcast_frames(settings, rest)
        }
        [section, command] if section == "player" && command == "ping" => ping_player(settings),
        [section, command, track_id, flag]
            if section == "track" && command == "inspect" && flag == "--json" =>
        {
            print_track_inspect(settings, parse_i64("track id", track_id)?)
        }
        [section, command, playlist_id, path]
            if section == "playlist" && command == "export-musicl" =>
        {
            export_musicl(settings, parse_i64("playlist id", playlist_id)?, path)
        }
        [section, command, rest @ ..] if section == "playlist" && command == "play" => {
            play_playlist(settings, rest)
        }
        [section, command, track_id] if section == "playback" && command == "set-track" => {
            set_track(settings, parse_i64("track id", track_id)?)
        }
        [section, command, position_ms] if section == "playback" && command == "position" => {
            update_position(settings, parse_u64("position ms", position_ms)?)
        }
        [section, command] if section == "playback" && command == "next" => skip_next(settings),
        [section, command] if section == "playback" && command == "previous" => {
            skip_previous(settings)
        }
        [section, command] if section == "playback" && command == "pause" => {
            pause_playback(settings, true)
        }
        [section, command] if section == "playback" && command == "resume" => {
            pause_playback(settings, false)
        }
        [section, command] if section == "playback" && command == "stop" => stop_playback(settings),
        _ => Err(anyhow!("unsupported command\n\n{}", help_text())),
    }
}

#[derive(Default)]
struct CliConfig {
    path: Option<std::path::PathBuf>,
    snapshot: std::cell::OnceCell<Result<config::ConfigSnapshot>>,
    node: std::cell::OnceCell<crate::node_services::NodeStartup>,
}

impl CliConfig {
    fn snapshot(&self) -> Result<&config::ConfigSnapshot> {
        self.snapshot
            .get_or_init(|| {
                let path = self.path.clone().map_or_else(config::config_path, Ok)?;
                config::load_config_snapshot(&path)
            })
            .as_ref()
            .map_err(|error| anyhow!("{error:#}"))
    }

    fn node(&self) -> Result<&crate::node_services::NodeStartup> {
        if let Some(node) = self.node.get() {
            return Ok(node);
        }
        let settings = self.snapshot()?.node_settings()?;
        Ok(self.node.get_or_init(|| {
            let node = crate::node_services::NodeStartup::prepare(Ok(settings), false);
            if let Some(notice) = &node.notice {
                eprintln!("{notice}");
            }
            node
        }))
    }
}

fn take_session_writer_lease(
    settings: &CliConfig,
) -> Result<crate::session_lease::SessionWriterLease> {
    let db_path = settings
        .snapshot()?
        .db_path
        .as_ref()
        .map_err(|issue| *issue)?;
    match crate::session_lease::try_acquire(db_path, playback::DEFAULT_SESSION_ID)? {
        crate::session_lease::LeaseAttempt::Acquired(lease) => Ok(lease),
        crate::session_lease::LeaseAttempt::HeldByOtherProcess => anyhow::bail!(
            "The desktop app owns the Show session of {}. Close the app. Or use a configuration whose db_path names a different database.",
            db_path.display()
        ),
    }
}

fn open_configured_db(settings: &CliConfig) -> Result<Connection> {
    let snapshot = settings.snapshot()?;
    let db_path = snapshot.db_path.as_ref().map_err(|issue| *issue)?;
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).context("prepare database directory")?;
    }
    match db::open_db(db_path) {
        Ok(prepared) => {
            eprintln!(
                "{}",
                crate::view_models::startup::preparation_report(&prepared.receipt)
            );
            Ok(prepared.connection)
        }
        Err(error) => {
            if let Some(preparation) = error.downcast_ref::<crate::db::startup::PreparationError>()
            {
                eprintln!(
                    "{}",
                    crate::view_models::startup::preparation_failure_report(preparation)
                );
            }
            Err(error)
        }
    }
}

fn open_configured_db_with_music_dir(
    settings: &CliConfig,
) -> Result<(std::path::PathBuf, Connection)> {
    let (music_dir, conn) = open_configured_db_with_music_dir_without_repair(settings)?;
    let db_path = settings
        .snapshot()?
        .db_path
        .as_ref()
        .map_err(|issue| *issue)?;
    match crate::startup::prepare_local_paths(&conn, &music_dir, db_path) {
        Ok(true) => eprintln!("App could not finish local path repair. App verified music storage and SQLite; completed changes and remaining bindings are retained. Only validated relative bindings can drive file operations."),
        Ok(false) => {},
        Err(outcome) => return Err(anyhow!("App cannot use core storage after path repair: {}", outcome.issues.iter().map(|issue| issue.cause.as_str()).collect::<Vec<_>>().join("; "))),
    }
    Ok((music_dir, conn))
}

fn open_configured_db_with_music_dir_without_repair(
    settings: &CliConfig,
) -> Result<(std::path::PathBuf, Connection)> {
    let snapshot = settings.snapshot()?;
    let music_dir = snapshot.music_dir.clone()?;
    let conn = open_configured_db(settings)?;
    Ok((music_dir, conn))
}

fn configured_relay_client(settings: &CliConfig, endpoint: Option<&str>) -> Result<api::Client> {
    let base_url = match endpoint {
        Some(endpoint) => config::check_musicindex_base(endpoint)?,
        None => settings.node()?.relay_base.clone()?,
    };
    Ok(api::Client::new_with_base_url(base_url))
}

fn configured_musicindex_endpoint(settings: &CliConfig) -> Result<String> {
    Ok(settings.node()?.endpoint.require()?.to_owned())
}

fn configured_broadcast_registry<'a>(
    settings: &CliConfig,
    conn: &'a Connection,
) -> Result<BroadcastRegistry<'a>> {
    let endpoint = settings
        .node()?
        .relay_base
        .as_deref()
        .map_err(|issue| *issue)?;
    BroadcastRegistry::new(conn, endpoint)
}

fn configured_broadcast_host(settings: &CliConfig) -> Result<config::BroadcastHostConfig> {
    settings.snapshot()?.broadcast().selected_host().cloned()
}

fn print_now_playing(settings: &CliConfig, args: &[String]) -> Result<()> {
    parse_now_playing_options(args)?;
    let conn = open_configured_db(settings)?;
    let update = playback::now_playing_update(&conn, playback::DEFAULT_SESSION_ID)?
        .context("no current playback session")?;
    print_json(&update)
}

fn check_liveitem_health(settings: &CliConfig, args: &[String]) -> Result<()> {
    let options = parse_live_options(args)?;
    anyhow::ensure!(!options.json, "liveitem health does not support --json");

    let client = configured_relay_client(settings, options.endpoint.as_deref())?;
    println!("{}", client.health()?);
    Ok(())
}

fn print_liveitem_latest(settings: &CliConfig, event_id: &str, args: &[String]) -> Result<()> {
    let options = parse_live_options(args)?;
    anyhow::ensure!(options.json, "liveitem latest requires --json");

    let mut endpoint = options.endpoint;
    if endpoint.is_none() {
        if let Ok(conn) = open_configured_db(settings) {
            endpoint =
                db::broadcast_event_by_event_id(&conn, event_id)?.map(|event| event.endpoint);
        }
    }
    let client = configured_relay_client(settings, endpoint.as_deref())?;
    if let Some(response) = client.fetch_live_metadata_optional(event_id)? {
        return print_json(&response);
    }

    print_json(&LiveMetadataMissing {
        event_id,
        found: false,
        error: "metadata_not_found",
        message: "no metadata has been published for this live item yet",
    })
}

fn print_broadcast_events(settings: &CliConfig, args: &[String]) -> Result<()> {
    parse_json_only_options("broadcast events list", args)?;
    let conn = open_configured_db(settings)?;
    print_json(&db::broadcast_events(&conn)?)
}

fn create_broadcast_event(settings: &CliConfig, args: &[String]) -> Result<()> {
    let options = parse_broadcast_event_create_options(args)?;
    anyhow::ensure!(options.json, "broadcast events create requires --json");

    let conn = open_configured_db(settings)?;
    let registry = configured_broadcast_registry(settings, &conn)?;
    let created = registry.create_event(options.label.as_deref())?;
    print_json(&created)
}

fn add_reserved_broadcast_event(
    settings: &CliConfig,
    event_id: &str,
    args: &[String],
) -> Result<()> {
    let options = parse_broadcast_event_add_reserved_options(args)?;
    anyhow::ensure!(
        options.json,
        "broadcast events add-reserved requires --json"
    );
    let token_file = options
        .token_file
        .context("broadcast events add-reserved requires --token-file <path>")?;

    let conn = open_configured_db(settings)?;
    let registry = configured_broadcast_registry(settings, &conn)?;
    let added = registry.add_reserved_event(event_id, &token_file, options.label.as_deref())?;
    print_json(&added)
}

fn forget_broadcast_event(settings: &CliConfig, event_id: &str, args: &[String]) -> Result<()> {
    let json = match args {
        [] => false,
        [flag] if flag == "--json" => true,
        _ => {
            return Err(anyhow!(
                "broadcast events forget accepts only --json as an extra argument"
            ))
        }
    };
    let conn = open_configured_db(settings)?;
    let targets = configured_broadcast_host(settings)
        .map_err(|error| format!("{error:#}"))
        .and_then(|host| {
            targets_of_each_instance(&host, |instance| {
                publisher_targets::list_targets(&host.transport, instance)
                    .map_err(|error| format!("{instance}: {error:#}"))
            })
        });
    forget_with_target_list(&conn, event_id, &targets, json)
}

/// The targets of the private instance and of each show instance. One failed
/// read fails the full list, because a target that `HitIt` did not read can
/// use the token file (ADR 0110 Decision 6).
fn targets_of_each_instance(
    host: &config::BroadcastHostConfig,
    read: impl Fn(&str) -> std::result::Result<publisher_targets::PublisherTargetList, String>,
) -> std::result::Result<publisher_targets::PublisherTargetList, String> {
    let mut targets = Vec::new();
    let shows = host.show_instances.iter().map(|show| show.name.as_str());
    for instance in std::iter::once(host.instance_name.as_str())
        .chain(shows.filter(|name| *name != host.instance_name))
    {
        targets.extend(read(instance)?.targets);
    }
    Ok(publisher_targets::PublisherTargetList { targets })
}

/// `Forget` with a target list that the caller read (ADR 0110 Decision 6).
fn forget_with_target_list(
    conn: &Connection,
    event_id: &str,
    targets: &std::result::Result<publisher_targets::PublisherTargetList, String>,
    json: bool,
) -> Result<()> {
    let read = match targets {
        Ok(list) => TargetListRead::Read(&list.targets),
        Err(detail) => TargetListRead::Failed(detail),
    };
    let forgotten = crate::broadcast::registry::forget_local_event(conn, event_id, read)?
        .with_context(|| format!("broadcast event not found: {event_id}"))?;
    if json {
        return print_json(&forgotten);
    }
    println!("forgot broadcast event {}", forgotten.event.event_id);
    if let Some(reason) = forgotten.token_file_kept_reason {
        println!(
            "kept token file {}: {}",
            forgotten.event.token_path,
            reason.text()
        );
        if let Err(detail) = targets {
            eprintln!("target list read failed: {detail}");
        }
    }
    Ok(())
}

fn check_broadcast_event(settings: &CliConfig, event_id: &str, args: &[String]) -> Result<()> {
    parse_json_only_options("broadcast events check", args)?;
    let conn = open_configured_db(settings)?;
    let event =
        db::broadcast_event_by_event_id(&conn, event_id)?.context("broadcast event not found")?;
    let registry = BroadcastRegistry::new(&conn, &event.endpoint)?;
    let checked = registry.check_event(event_id)?;
    print_json(&checked)
}

fn print_broadcast_targets(settings: &CliConfig, args: &[String]) -> Result<()> {
    parse_json_only_options("broadcast targets list", args)?;
    let host = configured_broadcast_host(settings)?;
    let targets = publisher_targets::list_targets(&host.transport, &host.instance_name)?;
    print_json(&targets)
}

fn attach_broadcast_target(settings: &CliConfig, event_id: &str, args: &[String]) -> Result<()> {
    let options = parse_broadcast_target_attach_options(args)?;
    let conn = open_configured_db(settings)?;
    let event = db::broadcast_event_by_event_id(&conn, event_id)?
        .with_context(|| format!("broadcast event not found: {event_id}"))?;
    let host = configured_broadcast_host(settings)?;
    // ADR 0111 Decision 4: the CLI refuses the private instance before it runs a command.
    publisher_targets::refuse_private_instance(&host.instance_name, &options.instance)?;
    let targets = publisher_targets::list_targets(&host.transport, &options.instance)?;
    check_attach_replacement(
        &targets.targets,
        &options.target,
        &event.event_id,
        options.replace_event.as_deref(),
    )?;

    publisher_targets::attach_event(
        &host.transport,
        &host.instance_name,
        &options.instance,
        &options.target,
        &event.event_id,
        Path::new(&event.token_path),
    )?;

    println!(
        "attached broadcast event {} to publisher target {}",
        event.event_id, options.target
    );
    Ok(())
}

/// ADR 0110 Decision 7: attach replaces a different event only with `--replace-event`.
fn check_attach_replacement(
    targets: &[PublisherTarget],
    target_name: &str,
    event_id: &str,
    replace_event: Option<&str>,
) -> Result<()> {
    let current = targets
        .iter()
        .find(|target| target.name == target_name)
        .map(|target| target.event_id.as_str());
    match (current, replace_event) {
        (Some(current), replace) if current != event_id => {
            anyhow::ensure!(
                replace == Some(current),
                "target {target_name} carries event {current}, not the selected event {event_id}. \
                 To replace it, run the command again with --replace-event {current}"
            );
        }
        (_, Some(replace)) => {
            return Err(anyhow!(
                "--replace-event {replace} does not match: target {target_name} carries no different event"
            ));
        }
        _ => {}
    }
    Ok(())
}

fn print_broadcast_readiness(settings: &CliConfig, args: &[String]) -> Result<()> {
    parse_json_only_options("broadcast readiness", args)?;
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    let report = ApplicationQueryService::new().broadcast_readiness_report(&conn, &music_dir)?;
    print_json(&report)
}

fn repair_broadcast_routes(settings: &CliConfig) -> Result<()> {
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    let endpoint = configured_musicindex_endpoint(settings)?;
    let shared = Arc::new(Mutex::new(conn));
    let outcome = CommandBus::new().execute(
        RepairMissingPaymentRouteTags::new(shared, endpoint, music_dir),
        &CommandContext::next(),
    )?;
    print_json(outcome.value())
}

fn repair_broadcast_routes_for_track(settings: &CliConfig, track_id: i64) -> Result<()> {
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    let endpoint = configured_musicindex_endpoint(settings)?;
    let shared = Arc::new(Mutex::new(conn));
    let outcome = CommandBus::new().execute(
        RepairPaymentRoutesForTrack::new(shared, endpoint, music_dir, track_id),
        &CommandContext::next(),
    )?;
    print_json(outcome.value())
}

fn print_playlists(settings: &CliConfig) -> Result<()> {
    let conn = open_configured_db(settings)?;
    let rows = debug_contracts::playlists(&conn)?;
    print_json(&rows)
}

fn print_playlist_tracks(settings: &CliConfig, playlist_id: i64) -> Result<()> {
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    let rows = debug_contracts::playlist_tracks(&conn, playlist_id, &music_dir)?;
    print_json(&rows)
}

fn print_library_tracks(settings: &CliConfig) -> Result<()> {
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    let rows = debug_contracts::library_tracks(&conn, &music_dir)?;
    print_json(&rows)
}

fn repair_library_paths(settings: &CliConfig) -> Result<()> {
    let (music_dir, conn) = open_configured_db_with_music_dir_without_repair(settings)?;
    let repair = db::repair_local_file_paths(&conn, &music_dir)?;
    print_json(&repair)
}

/// ADR 0115: write the playlist as a `musicL` file and print the report.
fn export_musicl(settings: &CliConfig, playlist_id: i64, path: &str) -> Result<()> {
    use crate::application::commands::musicl_export;
    let conn = open_configured_db(settings)?;
    let report = musicl_export::export(&conn, playlist_id, std::path::Path::new(path), || {
        uuid::Uuid::new_v4().to_string()
    })?;
    print!("{}", musicl_export::report_text(&report));
    Ok(())
}

/// musicindex ADR 0101 R-TAG-2: no option gives the dry run. `--write
/// --backup-dir DIR` copies each file into `DIR` and then writes it.
fn retag_podcast_frames(settings: &CliConfig, options: &[String]) -> Result<()> {
    use crate::application::commands::podcast_frames;
    let backup_dir = match options {
        [] => None,
        [write, flag, dir] if write == "--write" && flag == "--backup-dir" => {
            Some(std::path::PathBuf::from(dir))
        }
        _ => {
            return Err(anyhow!(
                "usage: hitit library retag-podcast-frames [--write --backup-dir <absolute-path>]"
            ))
        }
    };
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    match backup_dir {
        None => {
            let plan = podcast_frames::plan_library(&conn, &music_dir)?;
            print!("{}", podcast_frames::plan_text(&plan));
            println!("Dry run: no file changed.");
        }
        Some(backup_dir) => {
            let report = podcast_frames::write_library(&conn, &music_dir, &backup_dir)?;
            print!("{}", podcast_frames::report_text(&report));
        }
    }
    Ok(())
}

fn print_track_inspect(settings: &CliConfig, track_id: i64) -> Result<()> {
    let (music_dir, conn) = open_configured_db_with_music_dir(settings)?;
    let row = debug_contracts::track_inspect(&conn, track_id, &music_dir)?;
    print_json(&row)
}

fn ping_player(settings: &CliConfig) -> Result<()> {
    let playback = settings.snapshot()?.playback()?;
    let driver = ConfiguredPlaybackDriver::from_config(&playback)?;
    driver.ping()?;
    println!("ok {}", playback.driver.as_str());
    Ok(())
}

fn play_playlist(settings: &CliConfig, args: &[String]) -> Result<()> {
    let options = parse_playlist_play_options(args)?;
    let _lease = if options.dry_run {
        None
    } else {
        Some(take_session_writer_lease(settings)?)
    };
    let conn = open_configured_db(settings)?;
    let update = if options.dry_run {
        playback::dry_run_playlist_at(
            &conn,
            options.playlist_id,
            options.position,
            playback::DEFAULT_SESSION_ID,
        )?
    } else {
        playback::play_playlist_at(
            &conn,
            options.playlist_id,
            options.position,
            playback::DEFAULT_SESSION_ID,
        )?
    };
    print_json(&update)
}

fn set_track(settings: &CliConfig, track_id: i64) -> Result<()> {
    let _lease = take_session_writer_lease(settings)?;
    let conn = open_configured_db(settings)?;
    let update = playback::set_track(&conn, track_id, playback::DEFAULT_SESSION_ID)?;
    print_json(&update)
}

fn update_position(settings: &CliConfig, position_ms: u64) -> Result<()> {
    let _lease = take_session_writer_lease(settings)?;
    let conn = open_configured_db(settings)?;
    let update = playback::update_position(&conn, position_ms, playback::DEFAULT_SESSION_ID)?;
    print_json(&update)
}

fn pause_playback(settings: &CliConfig, paused: bool) -> Result<()> {
    let _lease = take_session_writer_lease(settings)?;
    let conn = open_configured_db(settings)?;
    let update = playback::update_paused(&conn, paused, playback::DEFAULT_SESSION_ID)?;
    print_json(&update)
}

fn skip_next(settings: &CliConfig) -> Result<()> {
    let _lease = take_session_writer_lease(settings)?;
    let conn = open_configured_db(settings)?;
    let update = playback::skip_next(&conn, playback::DEFAULT_SESSION_ID)?;
    print_json(&update)
}

fn skip_previous(settings: &CliConfig) -> Result<()> {
    let _lease = take_session_writer_lease(settings)?;
    let conn = open_configured_db(settings)?;
    let update = playback::skip_previous(&conn, playback::DEFAULT_SESSION_ID)?;
    print_json(&update)
}

fn stop_playback(settings: &CliConfig) -> Result<()> {
    let _lease = take_session_writer_lease(settings)?;
    let conn = open_configured_db(settings)?;
    let session = playback::stop(&conn, playback::DEFAULT_SESSION_ID)?;
    println!(
        "stopped session {} at sequence {}",
        session.session_id, session.sequence
    );
    Ok(())
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    let json = serde_json::to_string_pretty(value).context("serialize JSON")?;
    println!("{json}");
    Ok(())
}

fn parse_i64(label: &str, value: &str) -> Result<i64> {
    value
        .parse::<i64>()
        .with_context(|| format!("parse {label} {value:?}"))
}

fn parse_u64(label: &str, value: &str) -> Result<u64> {
    value
        .parse::<u64>()
        .with_context(|| format!("parse {label} {value:?}"))
}

#[derive(Debug, Default)]
struct LiveOptions {
    json: bool,
    endpoint: Option<String>,
}

#[derive(Debug, Default)]
struct BroadcastEventCreateOptions {
    json: bool,
    label: Option<String>,
}

#[derive(Debug, Default)]
struct BroadcastEventAddReservedOptions {
    json: bool,
    label: Option<String>,
    token_file: Option<std::path::PathBuf>,
}

#[derive(Debug, Eq, PartialEq)]
struct BroadcastTargetAttachOptions {
    instance: String,
    target: String,
    replace_event: Option<String>,
}

#[derive(Debug, Default)]
struct NowPlayingOptions {
    json: bool,
}

#[derive(Debug)]
struct PlaylistPlayOptions {
    playlist_id: i64,
    position: i64,
    dry_run: bool,
}

#[derive(Debug, Serialize)]
struct LiveMetadataMissing<'a> {
    event_id: &'a str,
    found: bool,
    error: &'static str,
    message: &'static str,
}

fn parse_live_options(args: &[String]) -> Result<LiveOptions> {
    let mut options = LiveOptions::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                anyhow::ensure!(!options.json, "duplicate --json");
                options.json = true;
                index += 1;
            }
            "--endpoint" => {
                let value = option_value(args, index, "--endpoint")?;
                anyhow::ensure!(options.endpoint.is_none(), "duplicate --endpoint");
                options.endpoint = Some(value.to_string());
                index += 2;
            }
            flag => return Err(anyhow!("unsupported liveitem option {flag:?}")),
        }
    }
    Ok(options)
}

fn parse_broadcast_event_create_options(args: &[String]) -> Result<BroadcastEventCreateOptions> {
    let mut options = BroadcastEventCreateOptions::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                anyhow::ensure!(!options.json, "duplicate --json");
                options.json = true;
                index += 1;
            }
            "--label" => {
                let value = option_value(args, index, "--label")?;
                anyhow::ensure!(options.label.is_none(), "duplicate --label");
                options.label = Some(value.to_string());
                index += 2;
            }
            flag => {
                return Err(anyhow!(
                    "unsupported broadcast events create option {flag:?}"
                ))
            }
        }
    }
    Ok(options)
}

fn parse_broadcast_event_add_reserved_options(
    args: &[String],
) -> Result<BroadcastEventAddReservedOptions> {
    let mut options = BroadcastEventAddReservedOptions::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                anyhow::ensure!(!options.json, "duplicate --json");
                options.json = true;
                index += 1;
            }
            "--label" => {
                let value = option_value(args, index, "--label")?;
                anyhow::ensure!(options.label.is_none(), "duplicate --label");
                options.label = Some(value.to_string());
                index += 2;
            }
            "--token-file" => {
                let value = option_value(args, index, "--token-file")?;
                anyhow::ensure!(options.token_file.is_none(), "duplicate --token-file");
                options.token_file = Some(std::path::PathBuf::from(value));
                index += 2;
            }
            flag => {
                return Err(anyhow!(
                    "unsupported broadcast events add-reserved option {flag:?}"
                ))
            }
        }
    }
    Ok(options)
}

fn parse_broadcast_target_attach_options(args: &[String]) -> Result<BroadcastTargetAttachOptions> {
    let mut instance = None;
    let mut target = None;
    let mut replace_event = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--instance" => {
                let value = option_value(args, index, "--instance")?;
                anyhow::ensure!(instance.is_none(), "duplicate --instance");
                instance = Some(value.trim().to_owned());
                index += 2;
            }
            "--target" => {
                let value = option_value(args, index, "--target")?;
                anyhow::ensure!(target.is_none(), "duplicate --target");
                target = Some(value.trim().to_owned());
                index += 2;
            }
            "--replace-event" => {
                let value = option_value(args, index, "--replace-event")?;
                anyhow::ensure!(replace_event.is_none(), "duplicate --replace-event");
                replace_event = Some(value.trim().to_owned());
                index += 2;
            }
            flag => {
                return Err(anyhow!(
                    "unsupported broadcast targets attach option {flag:?}"
                ))
            }
        }
    }

    let instance = instance.context(
        "broadcast targets attach requires --instance <show instance> (ADR 0111 Decision 4)",
    )?;
    anyhow::ensure!(
        !instance.is_empty(),
        "broadcast instance name cannot be empty"
    );
    let target = target.context("broadcast targets attach requires --target <name>")?;
    anyhow::ensure!(!target.is_empty(), "broadcast target name cannot be empty");
    Ok(BroadcastTargetAttachOptions {
        instance,
        target,
        replace_event,
    })
}

fn parse_json_only_options(command: &str, args: &[String]) -> Result<()> {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => {
                anyhow::ensure!(!json, "duplicate --json");
                json = true;
            }
            flag => return Err(anyhow!("unsupported {command} option {flag:?}")),
        }
    }
    anyhow::ensure!(json, "{command} requires --json");
    Ok(())
}

fn parse_now_playing_options(args: &[String]) -> Result<NowPlayingOptions> {
    let mut options = NowPlayingOptions::default();
    for arg in args {
        match arg.as_str() {
            "--json" => {
                anyhow::ensure!(!options.json, "duplicate --json");
                options.json = true;
            }
            flag => return Err(anyhow!("unsupported now-playing option {flag:?}")),
        }
    }
    anyhow::ensure!(options.json, "now-playing requires --json");
    Ok(options)
}

fn parse_playlist_play_options(args: &[String]) -> Result<PlaylistPlayOptions> {
    let mut dry_run = false;
    let mut position = 0;
    let mut position_seen = false;
    let mut playlist_id = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--dry-run" => {
                anyhow::ensure!(!dry_run, "duplicate --dry-run");
                dry_run = true;
                index += 1;
            }
            "--position" => {
                let value = option_value(args, index, "--position")?;
                anyhow::ensure!(!position_seen, "duplicate --position");
                position = parse_i64("playlist position", value)?;
                position_seen = true;
                index += 2;
            }
            value if value.starts_with("--") => {
                return Err(anyhow!("unsupported playlist play option {value:?}"));
            }
            value => {
                anyhow::ensure!(playlist_id.is_none(), "duplicate playlist id");
                playlist_id = Some(parse_i64("playlist id", value)?);
                index += 1;
            }
        }
    }
    let playlist_id = playlist_id.context("playlist play requires <playlist-id>")?;
    anyhow::ensure!(position >= 0, "playlist position cannot be negative");
    Ok(PlaylistPlayOptions {
        playlist_id,
        position,
        dry_run,
    })
}

fn option_value<'a>(args: &'a [String], index: usize, flag: &str) -> Result<&'a str> {
    let value = args
        .get(index + 1)
        .with_context(|| format!("{flag} requires a value"))?;
    anyhow::ensure!(!value.starts_with("--"), "{flag} requires a value");
    Ok(value)
}

fn print_help() {
    println!("{}", help_text());
}

fn help_text() -> &'static str {
    "Usage:
  hitit --version
  hitit
  hitit now-playing --json
  hitit liveitem health [--endpoint <url>]
  hitit liveitem latest <event-id> --json [--endpoint <url>]
  hitit broadcast events list --json
  hitit broadcast events create --json [--label <text>]
  hitit broadcast events add-reserved <event-id> --token-file <absolute-path> --json [--label <text>]
  hitit broadcast events forget <event-id> [--json]
  hitit broadcast events check <event-id> --json
  hitit broadcast targets list --json
  hitit broadcast targets attach <event-id> --instance <show instance> --target <name> [--replace-event <event-id>]
  hitit broadcast readiness --json
  hitit broadcast repair-routes --json
  hitit broadcast repair-routes <track-id> --json
  hitit playlists list --json
  hitit playlist tracks <playlist-id> --json
  hitit playlist export-musicl <playlist-id> <file-path>
  hitit library tracks --json
  hitit library repair-paths --json
  hitit library retag-podcast-frames [--write --backup-dir <absolute-path>]
  hitit player ping
  hitit track inspect <track-id> --json
  hitit playlist play <playlist-id> [--position <zero-based-position>]
  hitit playlist play <playlist-id> --dry-run [--position <zero-based-position>]
  hitit playback set-track <track-id>
  hitit playback position <ms>
  hitit playback next
  hitit playback previous
  hitit playback pause
  hitit playback resume
  hitit playback stop

No arguments starts the desktop UI. Phase 2 commands use the configured local
SQLite database and the default playback session. playlist play simulates
playback state without controlling an audio player."
}

#[cfg(test)]
mod tests {

    /// ADR 0110 Decision 6: `Forget` reads each instance, and one failed
    /// read keeps the token file.
    #[test]
    fn adr_0110_d6_forget_reads_the_targets_of_each_instance() {
        let show = |name: &str| config::ShowInstanceConfig {
            name: name.to_owned(),
            target: "default".to_owned(),
            config_file: String::new(),
            publisher_unit: String::new(),
            producer_unit: String::new(),
        };
        let host = config::BroadcastHostConfig {
            instance_name: "private".to_owned(),
            show_instances: vec![show("show-one"), show("show-two")],
            ..config::BroadcastHostConfig::default_local()
        };
        let list = |name: &str| publisher_targets::PublisherTargetList {
            targets: vec![publisher_targets::PublisherTarget {
                name: name.to_owned(),
                event_id: "event".to_owned(),
                token_file: std::path::PathBuf::from("/token"),
                stream_delay_secs: 0.0,
            }],
        };
        let all = targets_of_each_instance(&host, |name| Ok(list(name))).unwrap();
        let names: Vec<_> = all.targets.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["private", "show-one", "show-two"]);
        let failed = targets_of_each_instance(&host, |name| {
            if name == "show-two" {
                Err("no answer".to_owned())
            } else {
                Ok(list(name))
            }
        });
        assert_eq!(failed.err().as_deref(), Some("no answer"));
    }

    #[test]
    fn adr_0066_cli_shares_one_snapshot_and_requires_only_used_fields() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let db_path = temp.path().join("library.sqlite");
        let original = format!("music_dir = false\ndb_path = {:?}\nmusicindex_endpoint = 'http://127.0.0.1:9'\n[playback]\ndriver = 'broken'\n", db_path);
        std::fs::write(&path, &original).unwrap();
        let settings = CliConfig {
            path: Some(path.clone()),
            ..CliConfig::default()
        };
        assert_eq!(
            configured_musicindex_endpoint(&settings).unwrap(),
            "http://127.0.0.1:9"
        );
        let conn = open_configured_db(&settings).unwrap();
        assert!(db::broadcast_events(&conn).unwrap().is_empty());
        assert!(open_configured_db_with_music_dir(&settings).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        std::fs::write(
            &path,
            "musicindex_endpoint = 'http://127.0.0.1:10'\ndb_path = false",
        )
        .unwrap();
        assert_eq!(
            configured_musicindex_endpoint(&settings).unwrap(),
            "http://127.0.0.1:9"
        );
        assert!(open_configured_db(&settings).is_ok());
        let fresh = CliConfig {
            path: Some(path),
            ..CliConfig::default()
        };
        assert_eq!(
            configured_musicindex_endpoint(&fresh).unwrap(),
            "http://127.0.0.1:10"
        );
        assert!(open_configured_db(&fresh).is_err());
    }

    use super::*;

    #[test]
    fn adr_0130_liveitem_latest_uses_the_stored_event_endpoint() -> Result<()> {
        use crate::application::queries::name_lists::tests::serve_routes;

        let (endpoint, requests, _) =
            serve_routes(|_| r#"404 {"error":"metadata_not_found"}"#.to_owned(), 1);
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("config.toml");
        let db_path = temp.path().join("library.sqlite");
        let relay = crate::test_ports::fresh_local_listener()?;
        let relay_base = format!("http://{}", relay.local_addr()?);
        std::fs::write(
            &path,
            format!("db_path = {db_path:?}\nmusicindex_relay_override = {relay_base:?}\n"),
        )?;
        let settings = CliConfig {
            path: Some(path),
            ..CliConfig::default()
        };
        let node_settings = settings.snapshot()?.node_settings();
        let node = settings
            .node
            .get_or_init(|| crate::node_services::NodeStartup::for_app(node_settings));
        assert_eq!(node.relay_base.as_deref(), Ok(relay_base.as_str()));
        drop(relay);

        let conn = open_configured_db(&settings)?;
        let event_id = "stored-event";
        db::insert_broadcast_event(
            &conn,
            &db::BroadcastEventInput {
                event_id: event_id.into(),
                label: None,
                endpoint,
                token_path: "stored-event.token".into(),
                created_at: 0,
                last_checked_at: None,
                last_status: None,
                kind: db::BroadcastEventKind::Created,
            },
        )?;
        drop(conn);

        print_liveitem_latest(&settings, event_id, &["--json".into()])?;
        assert_eq!(
            *requests.lock().unwrap(),
            ["/v1/liveitems/stored-event/metadata"]
        );
        Ok(())
    }

    #[test]
    fn adr_0068_cli_writes_refuse_a_held_lease_without_session_changes() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let db_path = temp.path().join("library.sqlite");
        let cfg_path = temp.path().join("config.toml");
        std::fs::write(&cfg_path, format!("db_path = {db_path:?}\n"))?;
        let settings = CliConfig {
            path: Some(cfg_path),
            ..CliConfig::default()
        };
        let conn = open_configured_db(&settings)?;
        conn.execute("INSERT INTO feeds(feed_url, feed_guid, title) VALUES ('https://lease.test/feed', 'feed', 'Feed')", [])?;
        let feed_id = conn.last_insert_rowid();
        conn.execute("INSERT INTO tracks(feed_id, item_guid, track_title, is_in_library) VALUES (?1, 'track', 'Track', 1)", [feed_id])?;
        let track_id = conn.last_insert_rowid();
        db::mark_track_downloaded(
            &conn,
            track_id,
            &crate::library_path::LibraryRelativePath::for_test("track.mp3"),
            None,
        )?;
        let playlist_id = db::playlist_create(&conn, "Lease test")?;
        db::playlist_append(&conn, playlist_id, track_id)?;
        playback::play_playlist_at(&conn, playlist_id, 0, playback::DEFAULT_SESSION_ID)?;
        let before = format!(
            "{:?}",
            db::playback_session(&conn, playback::DEFAULT_SESSION_ID)?
        );
        let crate::session_lease::LeaseAttempt::Acquired(lease) =
            crate::session_lease::try_acquire(&db_path, playback::DEFAULT_SESSION_ID)?
        else {
            panic!("desktop lease");
        };
        let results = [
            play_playlist(&settings, &[playlist_id.to_string()]),
            set_track(&settings, track_id),
            update_position(&settings, 42000),
            skip_next(&settings),
            skip_previous(&settings),
            pause_playback(&settings, true),
            pause_playback(&settings, false),
            stop_playback(&settings),
        ];
        for result in results {
            let error = result.unwrap_err().to_string();
            assert!(
                error.contains("desktop app owns the Show session"),
                "{error}"
            );
            assert!(error.contains(&db_path.display().to_string()), "{error}");
            assert!(error.contains("Close the app"), "{error}");
            assert!(
                error.contains("db_path names a different database"),
                "{error}"
            );
        }
        print_now_playing(&settings, &["--json".to_owned()])?;
        play_playlist(
            &settings,
            &[playlist_id.to_string(), "--dry-run".to_owned()],
        )?;
        assert_eq!(
            before,
            format!(
                "{:?}",
                db::playback_session(&conn, playback::DEFAULT_SESSION_ID)?
            )
        );

        let other_cfg = temp.path().join("other.toml");
        std::fs::write(
            &other_cfg,
            format!("db_path = {:?}\n", temp.path().join("other.sqlite")),
        )?;
        let other = CliConfig {
            path: Some(other_cfg),
            ..CliConfig::default()
        };
        let other_conn = open_configured_db(&other)?;
        let mut backup_conn = open_configured_db(&other)?;
        let backup = rusqlite::backup::Backup::new(&conn, &mut backup_conn)?;
        backup.run_to_completion(100, std::time::Duration::ZERO, None)?;
        drop(backup);
        update_position(&other, 123)?;
        assert_eq!(
            db::playback_session(&other_conn, playback::DEFAULT_SESSION_ID)?
                .unwrap()
                .position_ms,
            123
        );
        drop(lease);
        update_position(&settings, 456)?;
        assert_eq!(
            db::playback_session(&conn, playback::DEFAULT_SESSION_ID)?
                .unwrap()
                .position_ms,
            456
        );
        Ok(())
    }

    fn target(name: &str, event_id: &str) -> PublisherTarget {
        PublisherTarget {
            name: name.to_owned(),
            event_id: event_id.to_owned(),
            token_file: std::path::PathBuf::from("/fixture/token"),
            stream_delay_secs: 0.0,
        }
    }

    /// ADR 0110 Decision 7: attach refuses a different event and names both IDs.
    #[test]
    fn adr_0110_attach_refuses_a_different_event_without_the_matching_replace_option() {
        let targets = [target("default", "event-on-target")];

        let error = check_attach_replacement(&targets, "default", "event-selected", None)
            .expect_err("a different event needs --replace-event")
            .to_string();
        assert!(error.contains("event-on-target") && error.contains("event-selected"));

        let error =
            check_attach_replacement(&targets, "default", "event-selected", Some("event-wrong"))
                .expect_err("a wrong --replace-event is refused")
                .to_string();
        assert!(error.contains("event-on-target"));

        check_attach_replacement(
            &targets,
            "default",
            "event-selected",
            Some("event-on-target"),
        )
        .expect("the correct --replace-event continues");
        check_attach_replacement(&targets, "default", "event-on-target", None)
            .expect("the same event needs no option");
        check_attach_replacement(&targets, "other", "event-selected", None)
            .expect("a target without an event needs no option");
        assert!(check_attach_replacement(
            &targets,
            "other",
            "event-selected",
            Some("event-on-target")
        )
        .is_err());
    }

    #[test]
    fn adr_0110_attach_options_parse_replace_event() {
        let args = [
            "--instance",
            "show-1",
            "--target",
            "default",
            "--replace-event",
            "event-one",
        ]
        .map(str::to_owned);
        let options = parse_broadcast_target_attach_options(&args).unwrap();
        assert_eq!(options.replace_event.as_deref(), Some("event-one"));
        assert_eq!(options.instance, "show-1");
        let args = ["--instance", "show-1", "--target", "default"].map(str::to_owned);
        assert_eq!(
            parse_broadcast_target_attach_options(&args)
                .unwrap()
                .replace_event,
            None
        );
    }

    /// ADR 0111 Decision 4: `attach` has no default instance, and the private
    /// instance gets the same error as the app command.
    #[test]
    fn adr_0111_attach_needs_a_show_instance_and_refuses_the_private_one() {
        let args = ["--target", "default"].map(str::to_owned);
        let error = parse_broadcast_target_attach_options(&args).unwrap_err();
        assert!(error.to_string().contains("--instance"), "{error}");
        let args = ["--instance", "mixxx", "--target", "default"].map(str::to_owned);
        let options = parse_broadcast_target_attach_options(&args).unwrap();
        let error =
            publisher_targets::refuse_private_instance("mixxx", &options.instance).unwrap_err();
        assert!(error.to_string().contains("ADR 0111 Decision 4"), "{error}");
    }

    #[test]
    fn adr_0110_add_reserved_options_parse_token_file_and_label() {
        let args = [
            "--token-file",
            "/fixture/show.token",
            "--label",
            "Friday",
            "--json",
        ]
        .map(str::to_owned);
        let options = parse_broadcast_event_add_reserved_options(&args).unwrap();
        assert!(options.json);
        assert_eq!(options.label.as_deref(), Some("Friday"));
        assert_eq!(
            options.token_file,
            Some(std::path::PathBuf::from("/fixture/show.token"))
        );
        assert!(parse_broadcast_event_add_reserved_options(&["--x".to_owned()]).is_err());
    }

    #[test]
    fn help_lists_library_repair_paths_json_command() {
        assert!(help_text().contains("hitit library repair-paths --json"));
    }

    #[test]
    fn help_lists_broadcast_repair_routes_json_commands() {
        assert!(help_text().contains("hitit broadcast repair-routes --json"));
        assert!(help_text().contains("hitit broadcast repair-routes <track-id> --json"));
    }
}

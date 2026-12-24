//! Song part storage and publisher saves (ADR 0128 Decisions 2, 3, 5 and 6).

#![warn(clippy::pedantic)]

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gpui::Context;
use rusqlite::Connection;

use crate::application::{
    ApplicationCommand, CommandContext, CommandError, CommandOutcome, CommandResult,
};
use crate::broadcast::control::{CommandRunner, ProcessCommandRunner};
use crate::broadcast::publisher_show_value::{
    PublisherShowValueCommandError, PublisherShowValueControl, RemotePercentage, ShowValueRoute,
};
use crate::broadcast::publisher_targets::PublisherTargetControl;
use crate::broadcast::studio::{LiveValue, StudioReply};
use crate::config::{BroadcastHostConfig, ProducerKind};
use crate::localization::{label, message};
use crate::runtime::studio_live_items::StudioResult;

use super::TopApp;

type Reports = Vec<(String, SystemTime)>;

/// The show value saves wait here, so that only one runs at a time. Each
/// save runs in the sequence that Studio accepted it. Thus an older `set`
/// cannot run after a newer `clear` (ADR 0128 Decision 5).
///
/// `running` holds the session generation of the running save. A session
/// change drops the result of that save, so a save of an older generation
/// does not stop the queue.
#[derive(Default)]
pub(super) struct ShowValueQueue {
    waiting: std::collections::VecDeque<ShowValueSave>,
    running: Option<u64>,
}

impl ShowValueQueue {
    /// Adds a save and gives the save to start now, if no save runs.
    fn push(&mut self, save: ShowValueSave, generation: u64) -> Option<ShowValueSave> {
        self.waiting.push_back(save);
        self.next(generation)
    }

    /// Records the end of the running save and gives the next save.
    fn finish(&mut self, generation: u64) -> Option<ShowValueSave> {
        self.running = None;
        self.next(generation)
    }

    fn next(&mut self, generation: u64) -> Option<ShowValueSave> {
        if self.running == Some(generation) {
            return None;
        }
        let save = self.waiting.pop_front()?;
        self.running = Some(generation);
        Some(save)
    }
}

#[derive(Clone, Debug)]
pub(super) struct ShowValueSave {
    pub(super) host: BroadcastHostConfig,
    pub(super) feed_guid: String,
    pub(super) live_values: Vec<LiveValue>,
    pub(super) payments: Option<(RemotePercentage, Vec<ShowValueRoute>)>,
}

impl ShowValueSave {
    pub(super) fn after_studio(self, result: &StudioResult) -> Option<Self> {
        let accepted = match result {
            Ok(StudioReply::Written(_) | StudioReply::Created(_)) => true,
            Ok(StudioReply::Operations { results, .. }) => {
                !results.is_empty() && results.iter().all(|operation| operation.result.is_ok())
            }
            _ => false,
        };
        accepted.then_some(self)
    }
}

pub(super) struct ReadSongPart {
    pub(super) conn: Arc<Mutex<Connection>>,
    pub(super) feed_guid: String,
}

impl ApplicationCommand for ReadSongPart {
    type Output = Option<u32>;
    fn execute(self, context: &CommandContext) -> CommandResult<Self::Output> {
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        let conn = self.conn.lock().map_err(|_| {
            CommandError::Query(label("studio-song-part-database-read-failed").into())
        })?;
        let part = crate::db::show_value_split::read(&conn, &self.feed_guid)
            .map_err(|error| CommandError::Query(error.to_string()))?;
        Ok(CommandOutcome::without_events(part))
    }
}

struct SaveShowValue {
    conn: Arc<Mutex<Connection>>,
    save: ShowValueSave,
}

impl SaveShowValue {
    fn execute_with_control<R: CommandRunner + Clone>(
        self,
        context: &CommandContext,
        runner: R,
    ) -> CommandResult<Reports> {
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        let mut reports = Vec::new();
        if let Some((part, _)) = &self.save.payments {
            let feed = self.save.feed_guid.as_str();
            let stored = self
                .conn
                .lock()
                .map_err(|_| {
                    message(
                        "studio-song-part-store-database-failed",
                        &[("feed", feed.into())],
                    )
                })
                .and_then(|conn| {
                    crate::db::show_value_split::write(&conn, feed, part.value()).map_err(|error| {
                        message(
                            "studio-song-part-store-failed",
                            &[("feed", feed.into()), ("error", error.to_string().into())],
                        )
                    })
                });
            if let Err(report) = stored {
                reports.push((report, SystemTime::now()));
            }
        }
        // The report names a missed part only for show payments, and only
        // when each target list gave an answer.
        let wants_part = self.save.payments.is_some();
        if self.save.host.producer == ProducerKind::Liquidsoap {
            if wants_part {
                reports.push((no_show_instance().into(), SystemTime::now()));
            }
            return Ok(CommandOutcome::without_events(reports));
        }
        let targets = PublisherTargetControl::new(runner.clone());
        let values = PublisherShowValueControl::new(runner);
        let mut kept = false;
        let mut all_listed = true;
        for instance in &self.save.host.show_instances {
            if instance.name == self.save.host.instance_name {
                continue;
            }
            if context.cancellation().is_cancelled() {
                return Err(CommandError::Cancelled);
            }
            let listed = match targets.list_targets(&self.save.host.transport, &instance.name) {
                Ok(list) => list,
                Err(error) => {
                    all_listed = false;
                    reports.push((
                        message(
                            "studio-publisher-targets-read-failed",
                            &[
                                ("instance", instance.name.as_str().into()),
                                ("error", error.to_string().into()),
                            ],
                        ),
                        SystemTime::now(),
                    ));
                    continue;
                }
            };
            if !listed.targets.iter().any(|target| {
                target.name == instance.target
                    && names_event(&self.save.live_values, &target.event_id)
            }) {
                continue;
            }
            kept = true;
            let result = match &self.save.payments {
                Some((part, routes)) => {
                    values.set_show_value(&self.save.host.transport, &instance.name, *part, routes)
                }
                None => values.clear_show_value(&self.save.host.transport, &instance.name),
            };
            if let Err(error) = result {
                reports.push((
                    publisher_show_value_report(&error, &instance.name),
                    SystemTime::now(),
                ));
            }
        }
        if wants_part && all_listed && !kept {
            reports.push((no_show_instance().into(), SystemTime::now()));
        }
        Ok(CommandOutcome::without_events(reports))
    }
}

fn no_show_instance() -> &'static str {
    label("studio-song-part-no-show-instance")
}

fn publisher_show_value_report(error: &PublisherShowValueCommandError, instance: &str) -> String {
    use PublisherShowValueCommandError::{
        CommandIo, CommandsUnavailable, ConfigNotFound, InputRefused, InvalidInput, NotReachable,
        Other, WriteFailed,
    };

    match error {
        NotReachable => message(
            "studio-publisher-host-unreachable",
            &[("instance", instance.into())],
        ),
        CommandsUnavailable => message(
            "studio-publisher-show-payments-unavailable",
            &[("instance", instance.into())],
        ),
        CommandIo { detail } => message(
            "studio-publisher-command-failed",
            &[
                ("instance", instance.into()),
                ("error", detail.as_str().into()),
            ],
        ),
        InvalidInput { detail } => message(
            "studio-publisher-show-payments-invalid",
            &[
                ("instance", instance.into()),
                ("error", detail.as_str().into()),
            ],
        ),
        Other { error, .. } => message(
            "studio-publisher-show-payments-change-failed",
            &[
                ("instance", instance.into()),
                ("error", error.as_str().into()),
            ],
        ),
        InputRefused { error } => message(
            "studio-publisher-show-payments-refused",
            &[
                ("instance", instance.into()),
                ("error", error.as_str().into()),
            ],
        ),
        ConfigNotFound { .. } => message(
            "studio-publisher-configuration-missing",
            &[("instance", instance.into())],
        ),
        WriteFailed { error } => message(
            "studio-publisher-show-payments-write-failed",
            &[
                ("instance", instance.into()),
                ("error", error.as_str().into()),
            ],
        ),
    }
}

// The two live values must name the target event (ADR 0123 Decision 5).
fn names_event(values: &[LiveValue], event_id: &str) -> bool {
    values
        .iter()
        .filter(|value| value.protocol == "socket.io")
        .any(|value| {
            let Ok(url) = reqwest::Url::parse(&value.uri) else {
                return false;
            };
            crate::broadcast::live_value::live_value_uri(url.as_str(), event_id)
                .is_ok_and(|uri| uri == value.uri)
                && crate::broadcast::live_value::live_item_uri(url.as_str(), event_id).is_ok_and(
                    |uri| {
                        values
                            .iter()
                            .any(|value| value.protocol == "musicindex" && value.uri == uri)
                    },
                )
        })
}

impl ApplicationCommand for SaveShowValue {
    type Output = Reports;
    fn execute(self, context: &CommandContext) -> CommandResult<Reports> {
        self.execute_with_control(context, ProcessCommandRunner)
    }
}

impl TopApp {
    pub(super) fn apply_studio_show_value(
        &mut self,
        request: &super::studio_show::StudioShowRequest,
        result: &StudioResult,
        cx: &mut Context<Self>,
    ) {
        if request.write && request.editor.is_some() {
            if let Some(save) = request
                .show_value
                .clone()
                .and_then(|save| save.after_studio(result))
            {
                let generation = self.command_runner.session().generation();
                if let Some(save) = self.show_value_saves.push(save, generation) {
                    self.save_studio_show_value(save, cx);
                }
            }
        }
    }

    fn save_studio_show_value(&mut self, save: ShowValueSave, cx: &mut Context<Self>) {
        let command = SaveShowValue {
            conn: Arc::clone(&self.conn),
            save,
        };
        crate::presentation::present_command(
            &self.command_runner,
            command,
            CommandContext::next(),
            cx,
            |this, reports, cx| {
                for (message, at) in reports {
                    this.record_studio_show_report(message, at, cx);
                }
                this.start_next_show_value_save(cx);
            },
            |this, error, cx| {
                this.record_studio_show_report(error.to_string(), SystemTime::now(), cx);
                this.start_next_show_value_save(cx);
            },
        );
    }

    fn start_next_show_value_save(&mut self, cx: &mut Context<Self>) {
        let generation = self.command_runner.session().generation();
        if let Some(save) = self.show_value_saves.finish(generation) {
            self.save_studio_show_value(save, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broadcast::control::CommandOutput;
    use crate::broadcast::studio::{
        StudioFailure, StudioOperation, StudioReportAction, WriteResult,
    };
    use crate::config::ShowInstanceConfig;

    const NO_INSTANCE: &str =
        "No show instance plays this event. The show recipients get no part of a boost.";

    #[derive(Clone, Default)]
    struct Stub {
        calls: Arc<Mutex<Vec<Vec<String>>>>,
        fail_list: bool,
        fail_write: bool,
        same_event: bool,
    }

    impl CommandRunner for Stub {
        fn run(&self, _: &str, args: &[String]) -> anyhow::Result<CommandOutput> {
            self.calls.lock().unwrap().push(args.to_vec());
            let listing = args.iter().any(|arg| arg == "list");
            let event = if self.same_event || args.iter().any(|arg| arg.contains("show-one/")) {
                "event"
            } else {
                "other"
            };
            let failed = if listing {
                self.fail_list
            } else {
                self.fail_write
            };
            Ok(CommandOutput {
                status: crate::broadcast::control::CommandExitStatus::new(
                    !failed,
                    Some(if failed { 13 } else { 0 }),
                ),
                stdout: if failed {
                    "{\"error\":\"write refused\"}".into()
                } else if listing {
                    serde_json::json!({"targets":[{"name":"show", "event_id": event, "token_file":"/unused", "stream_delay_secs":0}]}).to_string()
                } else {
                    "{}".into()
                },
                stderr: String::new(),
            })
        }
    }

    fn save() -> ShowValueSave {
        let host = BroadcastHostConfig {
            instance_name: "private".into(),
            show_instances: ["show-one", "show-two", "private"]
                .into_iter()
                .map(|name| ShowInstanceConfig {
                    name: name.into(),
                    target: "show".into(),
                    config_file: String::new(),
                    publisher_unit: String::new(),
                    producer_unit: String::new(),
                })
                .collect(),
            ..BroadcastHostConfig::default_local()
        };
        ShowValueSave {
            host,
            feed_guid: "feed".into(),
            live_values: vec![
                LiveValue {
                    protocol: "socket.io".into(),
                    uri: "https://relay.example/event?event_id=event".into(),
                },
                LiveValue {
                    protocol: "musicindex".into(),
                    uri: "https://relay.example/v1/liveitems/event".into(),
                },
            ],
            payments: Some((
                RemotePercentage::new(90).unwrap(),
                vec![ShowValueRoute {
                    recipient_name: Some("DJ".into()),
                    route_type: Some("lnaddress".into()),
                    address: Some("dj@example.com".into()),
                    split: Some(1.0),
                    fee: None,
                    custom_key: None,
                    custom_value: None,
                }],
            )),
        }
    }

    fn run(save: ShowValueSave, stub: Stub) -> (Reports, Arc<Mutex<Connection>>) {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::show_value_split::apply(&conn).unwrap();
        let conn = Arc::new(Mutex::new(conn));
        let result = SaveShowValue {
            conn: Arc::clone(&conn),
            save,
        }
        .execute_with_control(&CommandContext::next(), stub)
        .unwrap();
        (result.value().clone(), conn)
    }

    #[test]
    fn adr_0128_only_matching_show_instances_get_set_and_feed_payments_clear() {
        for feed in [false, true] {
            let mut save = save();
            if feed {
                save.payments = None;
            }
            let stub = Stub::default();
            let (reports, conn) = run(save, stub.clone());
            assert!(reports.is_empty(), "{reports:?}");
            let calls = stub.calls.lock().unwrap();
            assert_eq!(calls.len(), 3);
            assert!(calls
                .iter()
                .all(|args| !args.iter().any(|arg| arg.contains("private/"))));
            let writes: Vec<_> = calls
                .iter()
                .filter(|args| args.iter().any(|arg| arg == "show-value"))
                .collect();
            assert_eq!(writes.len(), 1);
            assert!(writes[0].iter().any(|arg| arg.contains("show-one/")));
            assert!(writes[0]
                .iter()
                .any(|arg| arg == if feed { "clear" } else { "set" }));
            if !feed {
                let routes = writes[0]
                    .iter()
                    .position(|arg| arg == "--routes-json")
                    .unwrap();
                let routes: serde_json::Value =
                    serde_json::from_str(&writes[0][routes + 1]).unwrap();
                assert_eq!(routes[0]["address"], "dj@example.com");
            }
            assert_eq!(
                crate::db::show_value_split::read(&conn.lock().unwrap(), "feed").unwrap(),
                if feed { None } else { Some(90) }
            );
        }
    }

    #[test]
    fn adr_0128_liquidsoap_runs_no_publisher_command() {
        for feed in [false, true] {
            let mut save = save();
            save.host.producer = ProducerKind::Liquidsoap;
            if feed {
                save.payments = None;
            }
            let stub = Stub::default();
            let reports = run(save, stub.clone()).0;
            assert!(stub.calls.lock().unwrap().is_empty());
            if feed {
                assert!(reports.is_empty(), "{reports:?}");
            } else {
                assert_eq!(reports.len(), 1);
                assert_eq!(reports[0].0, NO_INSTANCE);
            }
        }
    }

    #[test]
    fn adr_0128_each_failed_instance_has_one_report() {
        for fail_list in [false, true] {
            let stub = Stub {
                fail_list,
                fail_write: true,
                same_event: true,
                ..Default::default()
            };
            let (reports, _) = run(save(), stub);
            // A failed target list gives no false NO_INSTANCE report.
            assert_eq!(reports.len(), 2, "{reports:?}");
            for (report, instance) in reports.iter().zip(["show-one", "show-two"]) {
                assert!(report.0.contains(instance));
                if !fail_list {
                    assert!(report
                        .0
                        .contains("could not write the show payments file: write refused"));
                }
            }
        }
        let mut save = save();
        save.live_values.clear();
        let reports = run(save, Stub::default()).0;
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].0, NO_INSTANCE);
        let mut feed = super::tests::save();
        feed.live_values.clear();
        feed.payments = None;
        assert!(run(feed, Stub::default()).0.is_empty());
    }

    #[test]
    fn adr_0162_studio_publisher_reports_keep_each_complete_sentence() {
        use PublisherShowValueCommandError::{
            CommandIo, CommandsUnavailable, ConfigNotFound, InputRefused, InvalidInput,
            NotReachable, Other, WriteFailed,
        };

        for (error, expected) in [
            (
                NotReachable,
                "The publisher host of show-one cannot be reached.",
            ),
            (
                CommandsUnavailable,
                "The publisher of show-one cannot pay show recipients. Update the publisher.",
            ),
            (
                CommandIo {
                    detail: "connection closed".into(),
                },
                "The publisher command for show-one could not run: connection closed",
            ),
            (
                InvalidInput {
                    detail: "invalid route".into(),
                },
                "The show payments for show-one are not valid: invalid route",
            ),
            (
                Other {
                    code: None,
                    error: "request stopped".into(),
                },
                "The publisher of show-one could not change the show payments: request stopped",
            ),
            (
                InputRefused {
                    error: "invalid route".into(),
                },
                "The publisher of show-one refused the show payments: invalid route",
            ),
            (
                ConfigNotFound {
                    error: "file absent".into(),
                },
                "show-one has no publisher configuration. Make the show instance again.",
            ),
            (
                WriteFailed {
                    error: "write refused".into(),
                },
                "The publisher of show-one could not write the show payments file: write refused",
            ),
        ] {
            assert_eq!(publisher_show_value_report(&error, "show-one"), expected);
        }
    }

    #[test]
    fn adr_0162_studio_song_part_store_reports_keep_each_cause() {
        for (poisoned, expected) in [
            (false, "HitIt could not store the song part for feed: store the song part of the show feed"),
            (true, "HitIt could not store the song part for feed: HitIt could not open the song part database."),
        ] {
            let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
            if poisoned {
                let conn = Arc::clone(&conn);
                let worker = std::thread::spawn(move || {
                    let _lock = conn.lock().unwrap();
                    panic!("poison the database lock");
                });
                assert!(worker.join().is_err());
            }
            let result = SaveShowValue { conn, save: save() }
                .execute_with_control(&CommandContext::next(), Stub::default())
                .unwrap();
            let reports = result.value();
            assert_eq!(reports.len(), 1);
            assert_eq!(reports[0].0, expected);
        }
    }

    #[test]
    fn adr_0128_show_value_saves_run_one_at_a_time_in_sequence() {
        let named = |name: &str| ShowValueSave {
            feed_guid: name.into(),
            ..save()
        };
        let mut queue = ShowValueQueue::default();
        assert_eq!(queue.push(named("first"), 1).unwrap().feed_guid, "first");
        assert!(queue.push(named("second"), 1).is_none());
        assert!(queue.push(named("third"), 1).is_none());
        assert_eq!(queue.finish(1).unwrap().feed_guid, "second");
        assert_eq!(queue.finish(1).unwrap().feed_guid, "third");
        assert!(queue.finish(1).is_none());
        assert_eq!(queue.push(named("fourth"), 1).unwrap().feed_guid, "fourth");
        // A new session drops the result of the running save. The queue
        // does not wait for it.
        assert_eq!(queue.push(named("fifth"), 2).unwrap().feed_guid, "fifth");
    }

    #[test]
    fn adr_0128_refused_studio_saves_start_no_payment_save() {
        let refused = StudioFailure::Refused(crate::broadcast::studio::StudioRefusal {
            code: "live_item_invalid".into(),
            message: "Studio refused the save.".into(),
            field: None,
        });
        assert!(save().after_studio(&Err(refused.clone())).is_none());
        let operation = |result| StudioOperation {
            title: "Show".into(),
            action: StudioReportAction::Save,
            at: SystemTime::now(),
            result,
        };
        assert!(save()
            .after_studio(&Ok(StudioReply::Operations {
                created_guid: Some("created".into()),
                results: vec![operation(Ok(())), operation(Err(refused))]
            }))
            .is_none());
        assert!(save()
            .after_studio(&Ok(StudioReply::Written(WriteResult::default())))
            .is_some());
        assert!(save()
            .after_studio(&Ok(StudioReply::Operations {
                created_guid: Some("created".into()),
                results: vec![operation(Ok(()))]
            }))
            .is_some());
    }
}

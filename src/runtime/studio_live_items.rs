//! Blocking Studio operations on the session runtime (ADR 0040 and ADR 0123 Decision 12).

#![warn(clippy::pedantic)]

use std::time::SystemTime;

use tokio::sync::{mpsc, oneshot, watch};

use crate::application::session_lifecycle::SessionLifecycle;
use crate::broadcast::studio::{StudioCommand, StudioFailure, StudioPort, StudioReply};
use crate::localization::label;

pub type StudioResult = Result<StudioReply, StudioFailure>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioSnapshot {
    pub running: bool,
    pub completed_at: Option<SystemTime>,
    pub result: Option<StudioResult>,
}

pub(crate) struct StudioCompletion {
    pub(crate) result: StudioResult,
    pub(crate) at: SystemTime,
}

struct Request {
    command: StudioCommand,
    reply: oneshot::Sender<StudioCompletion>,
}

#[derive(Clone, Debug)]
pub struct StudioLiveItemsHandle {
    inbox: mpsc::Sender<Request>,
    snapshot: watch::Receiver<StudioSnapshot>,
}

impl StudioLiveItemsHandle {
    /// Queue a window command for the worker (ADR 0123 Decision 12).
    pub(crate) fn submit(
        &self,
        command: StudioCommand,
    ) -> Result<oneshot::Receiver<StudioCompletion>, StudioFailure> {
        let (reply, result) = oneshot::channel();
        self.inbox
            .try_send(Request { command, reply })
            .map_err(|_| worker_stopped())?;
        Ok(result)
    }

    /// Queue an operation without running it on the window thread.
    ///
    /// # Errors
    /// Returns a local failure if the worker stopped.
    pub async fn request(&self, command: StudioCommand) -> StudioResult {
        let (reply, result) = oneshot::channel();
        self.inbox
            .send(Request { command, reply })
            .await
            .map_err(|_| worker_stopped())?;
        Ok(result.await.map_err(|_| worker_stopped())?).and_then(|completion| completion.result)
    }

    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<StudioSnapshot> {
        self.snapshot.clone()
    }
}

pub(crate) fn worker_stopped() -> StudioFailure {
    StudioFailure::LocalFailure {
        message: label("studio-worker-stopped").into(),
    }
}

/// Start a session worker with a bounded inbox and a typed result for each request.
#[must_use]
pub fn spawn<P: StudioPort>(mut port: P, session: &SessionLifecycle) -> StudioLiveItemsHandle {
    let (inbox, mut requests) = mpsc::channel::<Request>(16);
    let (snapshot_tx, snapshot) = watch::channel(StudioSnapshot::default());
    let stop = session.stop_token();
    session.spawn_actor("Studio live item requests", async move {
        loop {
            let request = tokio::select! {
                biased;
                () = stop.cancelled() => break,
                request = requests.recv() => {
                    let Some(request) = request else { break };
                    request
                }
            };
            snapshot_tx.send_replace(StudioSnapshot {
                running: true,
                ..StudioSnapshot::default()
            });
            // Complete an admitted write after its sheet closes or the session stops.
            let work = tokio::task::spawn_blocking(move || {
                let result = execute(&mut port, request.command);
                (port, result, request.reply)
            })
            .await;
            let Ok((returned_port, result, reply)) = work else {
                snapshot_tx.send_replace(StudioSnapshot {
                    running: false,
                    completed_at: Some(SystemTime::now()),
                    result: Some(Err(worker_stopped())),
                });
                break;
            };
            port = returned_port;
            let at = SystemTime::now();
            snapshot_tx.send_replace(StudioSnapshot {
                running: false,
                completed_at: Some(at),
                result: Some(result.clone()),
            });
            let _ = reply.send(StudioCompletion { result, at });
        }
    });
    StudioLiveItemsHandle { inbox, snapshot }
}

/// Compound commands finish on the worker after the sheet closes.
fn execute(port: &mut impl StudioPort, command: StudioCommand) -> StudioResult {
    use crate::broadcast::studio::{StudioOperation, StudioReportAction};
    let mut reports = Vec::new();
    let mut created_guid = None;
    let (grant_id, items, values) = match command {
        StudioCommand::Prepare {
            grant_id,
            fields,
            values,
            existing,
        } => {
            let title = fields.title.clone().unwrap_or_default();
            let guid = if let Some(guid) = existing {
                // A retry updates the created item. It makes no second item.
                let patch = replacement_patch(*fields);
                port.execute(StudioCommand::Change {
                    grant_id,
                    guid: guid.clone(),
                    fields: Box::new(patch),
                })?;
                guid
            } else {
                let StudioReply::Created(created) =
                    port.execute(StudioCommand::Create { grant_id, fields })?
                else {
                    return Err(worker_stopped());
                };
                created.guid
            };
            created_guid = Some(guid.clone());
            reports.push(StudioOperation {
                title: title.clone(),
                action: StudioReportAction::SavePending,
                at: SystemTime::now(),
                result: Ok(()),
            });
            (grant_id, vec![(guid, title)], values)
        }
        StudioCommand::ReplaceLiveValues { grant_id, old, new } => {
            let StudioReply::LiveItems(list) =
                port.execute(StudioCommand::ListLiveItems { grant_id })?
            else {
                return Err(worker_stopped());
            };
            let items = list
                .items
                .into_iter()
                .filter(|item| {
                    matches!(item.status.as_str(), "pending" | "live")
                        && old.iter().all(|value| item.live_values.contains(value))
                })
                .map(|item| {
                    let title = item.fields.title.unwrap_or_else(|| item.guid.clone());
                    (item.guid, title)
                })
                .collect();
            (grant_id, items, new)
        }
        other => return port.execute(other),
    };
    for (guid, title) in items {
        for value in &values {
            let result = port
                .execute(StudioCommand::SetLiveValue {
                    grant_id,
                    guid: guid.clone(),
                    value: value.clone(),
                })
                .map(|_| ());
            reports.push(StudioOperation {
                title: title.clone(),
                action: StudioReportAction::SetLiveValue,
                at: SystemTime::now(),
                result,
            });
        }
    }
    Ok(StudioReply::Operations {
        created_guid,
        results: reports,
    })
}

fn replacement_patch(
    fields: crate::broadcast::studio::LiveItemFields,
) -> crate::broadcast::studio::LiveItemPatch {
    use crate::broadcast::studio::FieldPatch::{Clear, Set};
    crate::broadcast::studio::LiveItemPatch {
        title: fields.title.map_or(Clear, Set),
        description: fields.description.map_or(Clear, Set),
        image: fields.image.map_or(Clear, Set),
        start: fields.start.map_or(Clear, Set),
        end: fields.end.map_or(Clear, Set),
        enclosure: fields.enclosure.map_or(Clear, Set),
        content_link: fields.content_link.map_or(Clear, Set),
        value: fields.value.map_or(Clear, Set),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::broadcast::studio::{
        Created, FeedList, LiveItemList, LiveValue, Paired, PairingText, ShowStatus, StudioRefusal,
        WriteResult,
    };

    struct Stub {
        window_thread: std::thread::ThreadId,
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl StudioPort for Stub {
        fn execute(&mut self, command: StudioCommand) -> StudioResult {
            assert_ne!(std::thread::current().id(), self.window_thread);
            self.calls.lock().unwrap().push(format!("{command:?}"));
            match command {
                StudioCommand::Pair { .. } => Ok(StudioReply::Paired(Paired {
                    app_id: 7,
                    ..Paired::default()
                })),
                StudioCommand::RefreshFeeds => Ok(StudioReply::Feeds(FeedList::default())),
                StudioCommand::ListLiveItems { grant_id } => {
                    assert_eq!(grant_id, 42);
                    Ok(StudioReply::LiveItems(LiveItemList::default()))
                }
                StudioCommand::Create { grant_id, fields } => {
                    assert_eq!(grant_id, 42);
                    assert_eq!(fields.title.as_deref(), Some("Title"));
                    Ok(StudioReply::Created(Created {
                        guid: "new-guid".into(),
                        ..Created::default()
                    }))
                }
                StudioCommand::Change {
                    grant_id,
                    guid,
                    fields,
                } => {
                    assert_eq!((grant_id, guid.as_str()), (42, "guid"));
                    assert!(fields.title.is_keep());
                    Err(StudioFailure::Refused(StudioRefusal {
                        code: "draft_open".into(),
                        message: "Draft exists".into(),
                        field: None,
                    }))
                }
                StudioCommand::SetStatus {
                    status: ShowStatus::Ended,
                    ..
                } => Err(StudioFailure::NoAnswer {
                    host: "studio.example".into(),
                }),
                StudioCommand::Disconnect => Ok(StudioReply::Disconnected),
                _ => Ok(StudioReply::Written(WriteResult::default())),
            }
        }
    }

    #[tokio::test]
    async fn adr_0123_worker_runs_each_command_off_the_window_thread_with_typed_results() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let session = SessionLifecycle::new();
        let handle = spawn(
            Stub {
                window_thread: std::thread::current().id(),
                calls: calls.clone(),
            },
            &session,
        );
        let snapshot = handle.subscribe();
        assert!(!snapshot.borrow().running);
        let fields = crate::broadcast::studio::LiveItemFields {
            title: Some("Title".into()),
            ..Default::default()
        };
        let commands = [
            StudioCommand::Pair {
                relay_base: Ok("https://relay.example".into()),
                text: PairingText::parse("https://studio.example#pair=K7M2-Q9XD").unwrap(),
                connect_again: false,
            },
            StudioCommand::RefreshFeeds,
            StudioCommand::ListLiveItems { grant_id: 42 },
            StudioCommand::Create {
                grant_id: 42,
                fields: Box::new(fields),
            },
            StudioCommand::Change {
                grant_id: 42,
                guid: "guid".into(),
                fields: Box::default(),
            },
            StudioCommand::SetStatus {
                grant_id: 42,
                guid: "guid".into(),
                status: ShowStatus::Live,
            },
            StudioCommand::SetStatus {
                grant_id: 42,
                guid: "guid".into(),
                status: ShowStatus::Ended,
            },
            StudioCommand::SetLiveValue {
                grant_id: 42,
                guid: "guid".into(),
                value: LiveValue {
                    uri: "https://relay.example/event".into(),
                    protocol: "socket.io".into(),
                },
            },
            StudioCommand::RemoveLiveValue {
                grant_id: 42,
                guid: "guid".into(),
                protocol: Some("socket.io".into()),
            },
            StudioCommand::RemoveLiveValue {
                grant_id: 42,
                guid: "guid".into(),
                protocol: None,
            },
            StudioCommand::Delete {
                grant_id: 42,
                guid: "guid".into(),
            },
            StudioCommand::Disconnect,
        ];
        for (index, command) in commands.into_iter().enumerate() {
            let result = handle.request(command).await;
            match index {
                0 => assert!(matches!(
                    result,
                    Ok(StudioReply::Paired(Paired { app_id: 7, .. }))
                )),
                1 => assert!(matches!(result, Ok(StudioReply::Feeds(_)))),
                2 => assert!(matches!(result, Ok(StudioReply::LiveItems(_)))),
                3 => assert!(
                    matches!(&result, Ok(StudioReply::Created(created)) if created.guid == "new-guid")
                ),
                4 => assert!(
                    matches!(&result, Err(StudioFailure::Refused(refusal)) if refusal.code == "draft_open")
                ),
                6 => assert!(matches!(result, Err(StudioFailure::NoAnswer { .. }))),
                11 => assert_eq!(result, Ok(StudioReply::Disconnected)),
                _ => assert!(matches!(result, Ok(StudioReply::Written(_)))),
            }
            assert_eq!(snapshot.borrow().result.as_ref(), Some(&result));
            assert!(!snapshot.borrow().running);
            assert!(snapshot.borrow().completed_at.is_some());
        }
        assert_eq!(calls.lock().unwrap().len(), 12);
        assert!(!calls.lock().unwrap()[0].contains("K7M2"));
    }

    #[tokio::test]
    async fn adr_0123_closing_a_sheet_does_not_discard_the_worker_result() {
        let session = SessionLifecycle::new();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let handle = spawn(
            Stub {
                window_thread: std::thread::current().id(),
                calls: calls.clone(),
            },
            &session,
        );
        let mut snapshot = handle.subscribe();
        let (reply, receiver) = oneshot::channel();
        handle
            .inbox
            .send(Request {
                command: StudioCommand::Pair {
                    relay_base: Ok("https://relay.example".into()),
                    text: PairingText::parse("https://studio.example#pair=K7M2-Q9XD").unwrap(),
                    connect_again: false,
                },
                reply,
            })
            .await
            .unwrap();
        drop(receiver);
        loop {
            snapshot.changed().await.unwrap();
            if snapshot.borrow().completed_at.is_some() {
                break;
            }
        }
        assert_eq!(
            snapshot.borrow().result,
            Some(Ok(StudioReply::Paired(Paired {
                app_id: 7,
                ..Paired::default()
            })))
        );
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    struct EventItemsStub {
        items: Vec<crate::broadcast::studio::LiveItem>,
        writes: Arc<Mutex<Vec<(String, LiveValue)>>>,
        create_count: Arc<Mutex<usize>>,
        fail_value_once: bool,
    }

    impl StudioPort for EventItemsStub {
        fn execute(&mut self, command: StudioCommand) -> StudioResult {
            match command {
                StudioCommand::ListLiveItems { grant_id: 7 } => {
                    Ok(StudioReply::LiveItems(LiveItemList {
                        items: self.items.clone(),
                    }))
                }
                StudioCommand::Create { grant_id: 7, .. } => {
                    *self.create_count.lock().unwrap() += 1;
                    Ok(StudioReply::Created(Created {
                        guid: "created".into(),
                        ..Created::default()
                    }))
                }
                StudioCommand::Change {
                    grant_id: 7, guid, ..
                } => {
                    assert_eq!(guid, "created");
                    Ok(StudioReply::Written(WriteResult::default()))
                }
                StudioCommand::SetLiveValue {
                    grant_id: 7,
                    guid,
                    value,
                } => {
                    self.writes.lock().unwrap().push((guid, value));
                    if std::mem::take(&mut self.fail_value_once) {
                        Err(StudioFailure::NoAnswer {
                            host: "studio.example".into(),
                        })
                    } else {
                        Ok(StudioReply::Written(WriteResult::default()))
                    }
                }
                _ => panic!("unexpected worker command"),
            }
        }
    }

    fn values(event: &str) -> Vec<LiveValue> {
        vec![
            LiveValue {
                protocol: "socket.io".into(),
                uri: format!("https://relay.example/event?event_id={event}"),
            },
            LiveValue {
                protocol: "musicindex".into(),
                uri: format!("https://relay.example/v1/liveitems/{event}"),
            },
        ]
    }

    #[tokio::test]
    async fn adr_0123_replace_changes_only_pending_and_live_items_with_both_old_addresses() {
        use crate::broadcast::studio::{LiveItem, LiveItemFields};
        let old = values("old");
        let new = values("new");
        let items = [
            ("pending", "pending"),
            ("live", "live"),
            ("ended", "ended"),
            ("other", "pending"),
            ("one-address", "live"),
        ]
        .into_iter()
        .map(|(guid, status)| LiveItem {
            guid: guid.into(),
            status: status.into(),
            fields: LiveItemFields {
                title: Some(guid.into()),
                ..Default::default()
            },
            live_values: match guid {
                "other" => values("other"),
                "one-address" => vec![old[0].clone()],
                _ => old.clone(),
            },
        })
        .collect();
        let writes = Arc::new(Mutex::new(Vec::new()));
        let session = SessionLifecycle::new();
        let worker = spawn(
            EventItemsStub {
                items,
                writes: writes.clone(),
                create_count: Arc::default(),
                fail_value_once: false,
            },
            &session,
        );
        let before = SystemTime::now();
        let result = worker
            .request(StudioCommand::ReplaceLiveValues {
                grant_id: 7,
                old,
                new: new.clone(),
            })
            .await
            .unwrap();
        assert_eq!(
            *writes.lock().unwrap(),
            vec![
                ("pending".into(), new[0].clone()),
                ("pending".into(), new[1].clone()),
                ("live".into(), new[0].clone()),
                ("live".into(), new[1].clone())
            ]
        );
        let StudioReply::Operations { results, .. } = result else {
            panic!("operation reports")
        };
        assert_eq!(results.len(), 4);
        assert!(results.iter().all(|result| result.result.is_ok()
            && result.at >= before
            && result.at <= SystemTime::now()));
        assert_eq!(
            results
                .iter()
                .map(|result| result.title.as_str())
                .collect::<Vec<_>>(),
            ["pending", "pending", "live", "live"]
        );
    }

    #[tokio::test]
    async fn adr_0123_prepare_retries_live_values_on_the_created_item() {
        let writes = Arc::new(Mutex::new(Vec::new()));
        let creates = Arc::new(Mutex::new(0));
        let session = SessionLifecycle::new();
        let worker = spawn(
            EventItemsStub {
                items: vec![],
                writes: writes.clone(),
                create_count: creates.clone(),
                fail_value_once: true,
            },
            &session,
        );
        let prepare = |existing| StudioCommand::Prepare {
            grant_id: 7,
            existing,
            fields: Box::new(crate::broadcast::studio::LiveItemFields {
                title: Some("Show".into()),
                ..Default::default()
            }),
            values: values("event"),
        };
        let StudioReply::Operations {
            created_guid,
            results,
        } = worker.request(prepare(None)).await.unwrap()
        else {
            panic!("prepare reports")
        };
        assert_eq!(created_guid.as_deref(), Some("created"));
        assert!(results.iter().any(|operation| operation.result.is_err()));
        let StudioReply::Operations { results, .. } =
            worker.request(prepare(created_guid)).await.unwrap()
        else {
            panic!("retry reports")
        };
        assert!(results.iter().all(|operation| operation.result.is_ok()));
        assert_eq!(*creates.lock().unwrap(), 1);
        assert!(writes
            .lock()
            .unwrap()
            .iter()
            .all(|(guid, _)| guid == "created"));
    }
}

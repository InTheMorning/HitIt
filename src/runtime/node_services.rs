//! Checks node changes and refreshes stored bases (ADRs 0040 and 0130).

#![warn(clippy::pedantic)]

use chrono::Utc;
use tokio::sync::{oneshot, watch};
use tokio_util::sync::CancellationToken;

use crate::application::session_lifecycle::SessionLifecycle;
use crate::node_services::{
    self, HttpNodeNetwork, NodeError, NodeSettings, Resolution, StoredBases, READ_INTERVAL,
};

type NodeCheckResult = Result<StoredBases, NodeError>;

pub(crate) fn check(
    session: &SessionLifecycle,
    draft: NodeSettings,
) -> oneshot::Receiver<NodeCheckResult> {
    let (send, receive) = oneshot::channel();
    session.spawn_actor("Check the Music Index node", async move {
        let result = tokio::task::spawn_blocking(move || {
            node_services::check_change(&HttpNodeNetwork, &draft.node, &draft.overrides)
        })
        .await;
        if let Ok(result) = result {
            let _ = send.send(result);
        }
    });
    receive
}

pub(crate) fn refresh(
    session: &SessionLifecycle,
    mut stored: StoredBases,
    cancel: CancellationToken,
) -> watch::Receiver<Option<StoredBases>> {
    let (send, receive) = watch::channel(None);
    let stop = session.stop_token();
    session.spawn_actor("Refresh the Music Index service bases", async move {
        let mut next_read = stored.next_read().unwrap_or_else(Utc::now);
        loop {
            let delay = (next_read - Utc::now()).to_std().unwrap_or_default();
            tokio::select! {
                biased;
                () = stop.cancelled() => break,
                () = cancel.cancelled() => break,
                () = send.closed() => break,
                () = tokio::time::sleep(delay) => {}
            }
            let previous = stored.clone();
            let result = tokio::task::spawn_blocking(move || {
                let settings = previous.settings.clone();
                node_services::resolve(
                    &HttpNodeNetwork,
                    &settings.node,
                    &settings.overrides,
                    Some(previous),
                    Utc::now(),
                )
            })
            .await;
            next_read = Utc::now() + READ_INTERVAL;
            if stop.is_cancelled() || cancel.is_cancelled() {
                break;
            }
            match result {
                Ok(Resolution::Updated(mut bases)) => {
                    bases.read_at = Utc::now();
                    next_read = bases.next_read().unwrap_or_else(Utc::now);
                    stored = bases;
                    send.send_replace(Some(stored.clone()));
                }
                Ok(Resolution::Cached(bases)) => {
                    next_read = bases.next_read().unwrap_or_else(Utc::now);
                }
                Ok(Resolution::Failed { .. }) => {}
                Err(_) => break,
            }
        }
    });
    receive
}

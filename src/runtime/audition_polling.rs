//! Isolated monitor polling and snapshot publication (ADR 0068, ADR 0040).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{oneshot, watch};

use crate::application::session_lifecycle::SessionLifecycle;
use crate::audition_owner::{AuditionOwner, AuditionSnapshot};
use crate::localization::label;
use crate::playback_driver::PlaybackDriver;

pub struct AuditionPollingHandle {
    snapshot: watch::Receiver<AuditionSnapshot>,
    shutdown: Option<oneshot::Sender<()>>,
}

impl AuditionPollingHandle {
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<AuditionSnapshot> {
        self.snapshot.clone()
    }
}

impl Drop for AuditionPollingHandle {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}

#[must_use]
pub fn spawn<D: PlaybackDriver + 'static>(
    owner: Arc<Mutex<AuditionOwner<D>>>,
    session: &SessionLifecycle,
) -> AuditionPollingHandle {
    let initial = owner
        .lock()
        .map_or_else(|_| failed_lock(), |owner| owner.snapshot());
    let (tx, rx) = watch::channel(initial);
    let (shutdown, mut shutdown_rx) = oneshot::channel();
    let stop = session.stop_token();
    session.spawn_actor("Audition player polling", async move {
        loop {
            tokio::select! {
                biased;
                () = stop.cancelled() => break,
                _ = &mut shutdown_rx => break,
                () = tokio::time::sleep(Duration::from_secs(1)) => {
                    let owner = owner.clone();
                    // Await the worker so session drain retains its resource ownership.
                    let result = tokio::task::spawn_blocking(move || {
                        owner.lock().map_or_else(|_| failed_lock(), |mut owner| owner.poll())
                    }).await;
                    match result {
                        Ok(snapshot) => { let _ = tx.send(snapshot); }
                        Err(_) => break,
                    }
                }
            }
        }
    });
    AuditionPollingHandle {
        snapshot: rx,
        shutdown: Some(shutdown),
    }
}

fn failed_lock() -> AuditionSnapshot {
    AuditionSnapshot {
        state: crate::audition_owner::AuditionState::Failed(
            label("show-audition-poll-lock-failed").into(),
        ),
        ..AuditionSnapshot::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback_driver::NullDriver;
    use crate::playback_owner::PlaybackOwner;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn adr_0068_a_blocked_audition_does_not_block_the_show_watch() {
        let session = SessionLifecycle::new();
        let owner = Arc::new(Mutex::new(AuditionOwner::new(NullDriver::new(), true)));
        let audition = spawn(owner.clone(), &session);
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let blocked = std::thread::spawn(move || {
            let _owner = owner.lock().unwrap();
            entered_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        });
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::init_schema(&conn).unwrap();
        crate::db::migrate_schema(&conn).unwrap();
        let show = crate::runtime::playback_polling::spawn(
            Arc::new(Mutex::new(PlaybackOwner::new(
                NullDriver::new(),
                crate::playback::DEFAULT_SESSION_ID,
                "/music",
            ))),
            Arc::new(Mutex::new(conn)),
            &session,
        );
        let mut watch = show.subscribe();
        let result = tokio::time::timeout(Duration::from_secs(4), watch.changed()).await;
        release_tx.send(()).unwrap();
        blocked.join().unwrap();
        assert!(matches!(result, Ok(Ok(()))));
        session.begin_drain();
        drop(audition);
        drop(show);
    }
}

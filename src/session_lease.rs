//! Show session writer lease (ADR 0068, packet 005).

#![warn(clippy::pedantic)]

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

use anyhow::{Context, Result};

/// Keeps the exclusive advisory lock until this value is dropped.
#[derive(Debug)]
pub struct SessionWriterLease {
    file: File,
}

impl Drop for SessionWriterLease {
    fn drop(&mut self) {
        // Release the lock before the file closes. A concurrent fork can keep the file until exec.
        let _ = self.file.unlock();
    }
}

/// The session writer lease availability.
#[derive(Debug)]
pub enum LeaseAttempt {
    Acquired(SessionWriterLease),
    HeldByOtherProcess,
}

/// Lock the session lease file if it is available.
/// The operating system releases the lock when `HitIt` stops.
///
/// # Errors
/// Returns an error if the lease file cannot be opened or locked.
pub fn try_acquire(db_path: &Path, session_id: &str) -> Result<LeaseAttempt> {
    let name = db_path
        .file_name()
        .context("database path has no file name")?;
    anyhow::ensure!(
        !session_id.is_empty() && !session_id.contains(['/', '\\']),
        "session ID cannot be empty or contain a path separator"
    );
    let mut lease_name = name.to_os_string();
    lease_name.push(format!(".session-{session_id}.lease"));
    let parent = db_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).context("create session lease folder")?;
    let path = parent.join(lease_name);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .with_context(|| format!("open session lease {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(LeaseAttempt::Acquired(SessionWriterLease { file })),
        Err(TryLockError::WouldBlock) => Ok(LeaseAttempt::HeldByOtherProcess),
        Err(TryLockError::Error(error)) => {
            Err(error).with_context(|| format!("lock session lease {}", path.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};

    #[test]
    fn adr_0068_lease_excludes_same_session_until_drop() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("nested/library.sqlite");
        let LeaseAttempt::Acquired(first) = try_acquire(&db, "default").unwrap() else {
            panic!("first lease");
        };
        assert!(matches!(
            try_acquire(&db, "default").unwrap(),
            LeaseAttempt::HeldByOtherProcess
        ));
        assert!(matches!(
            try_acquire(&db, "other").unwrap(),
            LeaseAttempt::Acquired(_)
        ));
        assert!(matches!(
            try_acquire(&temp.path().join("other.sqlite"), "default").unwrap(),
            LeaseAttempt::Acquired(_)
        ));
        drop(first);
        assert!(db
            .with_file_name("library.sqlite.session-default.lease")
            .exists());
        assert!(matches!(
            try_acquire(&db, "default").unwrap(),
            LeaseAttempt::Acquired(_)
        ));
    }

    #[test]
    fn adr_0068_forced_process_end_releases_lease() {
        const MARKER: &str = "HITIT_SESSION_LEASE_CHILD_DB";
        if let Some(db) = std::env::var_os(MARKER) {
            let LeaseAttempt::Acquired(_lease) = try_acquire(Path::new(&db), "default").unwrap()
            else {
                panic!("child lease");
            };
            println!("lease ready");
            std::io::stdout().flush().unwrap();
            loop {
                std::thread::park();
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("library.sqlite");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "session_lease::tests::adr_0068_forced_process_end_releases_lease",
                "--nocapture",
            ])
            .env(MARKER, &db)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            assert_ne!(
                output.read_line(&mut line).unwrap(),
                0,
                "child ended before lease"
            );
            if line.trim() == "lease ready" {
                break;
            }
            line.clear();
        }
        assert!(matches!(
            try_acquire(&db, "default").unwrap(),
            LeaseAttempt::HeldByOtherProcess
        ));
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        assert!(matches!(
            try_acquire(&db, "default").unwrap(),
            LeaseAttempt::Acquired(_)
        ));
    }
}

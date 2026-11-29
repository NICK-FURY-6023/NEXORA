//! Restart-safe snapshots of in-memory session state.
//!
//! A snapshot records only durable state: status, position, volume, queue,
//! track and output format. Live playback handles, broadcast channels and
//! event subscriptions are deliberately not saved; a restored session starts
//! with no playback task attached.
//!
//! Snapshot files carry a schema version and are written with a temp-file +
//! fsync + rename sequence. The previously valid generation is kept in a
//! sibling backup, so a crash that leaves the main file truncated cannot lose
//! the last good snapshot.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nexora_audio_types::AudioFormat;
use nexora_common::{SessionId, TrackId};
use nexora_error::{NexoraError, NexoraResult};
use serde::{Deserialize, Serialize};

use crate::{SessionManager, SessionRecord};

/// Schema version written into every new snapshot file.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

static SAVE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn current_schema_version() -> u32 {
    SNAPSHOT_SCHEMA_VERSION
}

/// One session's durable state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshotEntry {
    #[serde(rename = "sessionId")]
    pub session_id: String,
    pub status: String,
    #[serde(rename = "currentTrack")]
    pub current_track: Option<String>,
    #[serde(rename = "positionMs")]
    pub position_ms: u64,
    pub volume: u8,
    pub queue: Vec<String>,
    pub output: AudioFormat,
}

/// A restart-safe view of every session that is still live.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    /// Schema version of this serialized form.
    #[serde(default = "current_schema_version")]
    pub schema_version: u32,
    pub sessions: Vec<SessionSnapshotEntry>,
}

impl Default for SessionSnapshot {
    fn default() -> Self {
        Self {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            sessions: Vec::new(),
        }
    }
}

/// Captures durable state from a running manager.
pub async fn snapshot(manager: &SessionManager) -> SessionSnapshot {
    let sessions = manager.sessions.read().await;
    let sessions = sessions
        .iter()
        .map(|(id, record)| SessionSnapshotEntry {
            session_id: id.as_str().to_owned(),
            status: record.status.clone(),
            current_track: record
                .current_track
                .as_ref()
                .map(|id| id.as_str().to_owned()),
            position_ms: record.position_ms,
            volume: record.volume,
            queue: record
                .queue
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect(),
            output: record.output.clone(),
        })
        .collect();
    SessionSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        sessions,
    }
}

/// Rebuilds a manager from a snapshot.
///
/// A session that was explicitly stopped is not restored, and no playback
/// task is attached: a restart resumes state, never audio.
pub fn restore_snapshot(snapshot: SessionSnapshot) -> NexoraResult<SessionManager> {
    if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
        return Err(NexoraError::invalid_input(
            "unsupported snapshot schema version",
        ));
    }
    let restored = SessionManager::new();
    for entry in snapshot.sessions {
        if entry.status == "stopped" {
            continue;
        }
        let session_id = SessionId::new(entry.session_id.clone())
            .map_err(|_| NexoraError::invalid_input("snapshot contains an invalid session id"))?;
        let current_track = entry
            .current_track
            .map(|id| TrackId::new(id).map_err(|_| NexoraError::invalid_input("invalid track id")))
            .transpose()?;
        let queue = entry
            .queue
            .into_iter()
            .map(|id| TrackId::new(id).map_err(|_| NexoraError::invalid_input("invalid queue id")))
            .collect::<NexoraResult<Vec<_>>>()?;
        // A restored session has no playback task attached, so it must not
        // claim to be playing. Pause it at the saved position instead.
        let status = if entry.status == "playing" {
            "paused".to_owned()
        } else {
            entry.status
        };
        let record = SessionRecord {
            status,
            current_track,
            position_ms: entry.position_ms,
            volume: entry.volume,
            queue: queue.into(),
            output: entry.output,
            playback: None,
            audio_out: None,
            playback_task: None,
        };
        restored
            .sessions
            .try_write()
            .map_err(|_| NexoraError::service("session state is busy"))?
            .insert(session_id, record);
    }
    Ok(restored)
}

/// Path of the sibling file holding the previous valid snapshot.
pub fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("sessions");
    let backup = format!(".{name}.bak");
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(backup),
        _ => PathBuf::from(backup),
    }
}

fn parent_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("sessions");
    let sequence = SAVE_SEQUENCE.fetch_add(1, Ordering::SeqCst);
    parent_dir(path).join(format!(".{name}.{}.{sequence}.tmp", std::process::id()))
}

/// Removes an unfinished snapshot file on every error or cancellation path.
#[derive(Debug)]
struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Best-effort directory fsync. File data is always fsynced before the rename;
/// a platform that cannot open a directory (notably Windows) simply skips this
/// final durability step.
async fn sync_parent_dir(directory: &Path) {
    let directory = directory.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(directory)?;
        file.sync_all()
    })
    .await;
}

/// Writes and fsyncs the temp file on a blocking worker. This uses only
/// `std::fs` and the workspace's existing Tokio features (no `io-util`).
async fn write_and_sync(target: &Path, bytes: &[u8]) -> NexoraResult<()> {
    let target = target.to_path_buf();
    let content = bytes.to_vec();
    let result = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        use std::io::Write;
        let mut file = std::fs::File::create(&target)?;
        file.write_all(&content)?;
        file.sync_all()
    })
    .await
    .map_err(|_| NexoraError::io("session snapshot write task failed"))?;
    result.map_err(|error| {
        NexoraError::io_with_source("session snapshot temp file cannot be written", error)
    })
}

/// Atomically writes a versioned snapshot as JSON under the caller's path.
///
/// The sequence is: write a unique temp file, fsync it, move the previous
/// snapshot to the backup, rename the temp file into place, then fsync the
/// parent directory. A crash at any point leaves either the main file or the
/// backup holding a valid generation.
pub async fn save_to_file(manager: &SessionManager, path: &Path) -> NexoraResult<()> {
    let snapshot = snapshot(manager).await;
    let bytes = serde_json::to_vec_pretty(&snapshot)
        .map_err(|_| NexoraError::service("session snapshot cannot be encoded"))?;

    let directory = parent_dir(path);
    let temporary = temp_path(path);
    let backup = backup_path(path);
    let mut temporary_guard = TempFileGuard::new(temporary.clone());

    write_and_sync(&temporary, &bytes).await?;

    if tokio::fs::try_exists(path).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&backup).await;
        tokio::fs::rename(path, &backup)
            .await
            .map_err(|_| NexoraError::io("previous session snapshot cannot be archived"))?;
    }

    if let Err(error) = tokio::fs::rename(&temporary, path).await {
        // Best-effort recovery: put the previous generation back.
        if tokio::fs::try_exists(&backup).await.unwrap_or(false) {
            let _ = tokio::fs::rename(&backup, path).await;
        }
        return Err(NexoraError::io_with_source(
            "session snapshot cannot be installed",
            error,
        ));
    }
    temporary_guard.disarm();

    sync_parent_dir(&directory).await;
    Ok(())
}

/// Reads a snapshot written by [`save_to_file`], falling back to the previous
/// valid generation when the main file is missing, truncated, corrupt, or
/// carries an unsupported schema version.
pub async fn load_from_file(path: &Path) -> NexoraResult<SessionManager> {
    if let Ok(bytes) = tokio::fs::read(path).await
        && let Ok(candidate) = serde_json::from_slice::<SessionSnapshot>(&bytes)
        && candidate.schema_version == SNAPSHOT_SCHEMA_VERSION
    {
        return restore_snapshot(candidate);
    }

    let backup = backup_path(path);
    let bytes = tokio::fs::read(&backup)
        .await
        .map_err(|_| NexoraError::service("no readable session snapshot generation"))?;
    let snapshot: SessionSnapshot = serde_json::from_slice(&bytes)
        .map_err(|_| NexoraError::invalid_input("session snapshot is not valid JSON"))?;
    if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
        return Err(NexoraError::invalid_input(
            "unsupported snapshot schema version",
        ));
    }
    restore_snapshot(snapshot)
}

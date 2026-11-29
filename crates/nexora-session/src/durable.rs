//! Restart-safe snapshots of in-memory session state.
//!
//! A snapshot records only durable state: status, position, volume, queue,
//! track and output format. Live playback handles, broadcast channels and
//! event subscriptions are deliberately not saved; a restored session starts
//! with no playback task attached.
//!
//! The file format carries a version, so a snapshot written by another build
//! is refused instead of being read as something it is not. A snapshot
//! without a version is read as version 1, which is the first format.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use nexora_audio_types::AudioFormat;
use nexora_common::{SessionId, TimestampMs, TrackId};
use nexora_error::{NexoraError, NexoraResult};
use serde::{Deserialize, Serialize};

use crate::{SessionManager, SessionRecord};

/// The snapshot format this build writes.
pub const SNAPSHOT_VERSION: u32 = 1;

/// Schema version written into every new snapshot file.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = SNAPSHOT_VERSION;

static SAVE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// The default lifetime of a restored session.
///
/// A session that was not touched for this long is dropped when the snapshot
/// is loaded: a restart does not resurrect a session from days ago.
pub const DEFAULT_SESSION_TTL: Duration = Duration::from_secs(24 * 60 * 60);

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
    /// When the session was last changed, in milliseconds since the epoch.
    ///
    /// A snapshot written before this field existed has no timestamp, which
    /// reads as zero and therefore expires.
    #[serde(rename = "updatedAtMs", default)]
    pub updated_at_ms: u64,
    /// The length of the current track, when known.
    #[serde(rename = "trackLengthMs", default)]
    pub track_length_ms: Option<u64>,
}

/// A restart-safe view of every session that is still live.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSnapshot {
    /// The format version of this snapshot.
    #[serde(default = "default_version")]
    pub version: u32,
    /// Schema version of this serialized form.
    #[serde(default = "current_schema_version")]
    pub schema_version: u32,
    pub sessions: Vec<SessionSnapshotEntry>,
}

impl Default for SessionSnapshot {
    fn default() -> Self {
        Self {
            version: SNAPSHOT_VERSION,
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            sessions: Vec::new(),
        }
    }
}

/// The version assumed for a snapshot file without a version field.
fn default_version() -> u32 {
    SNAPSHOT_VERSION
}

fn current_schema_version() -> u32 {
    SNAPSHOT_SCHEMA_VERSION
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
            updated_at_ms: record.updated_at_ms,
            track_length_ms: record.track_length_ms,
        })
        .collect();
    SessionSnapshot {
        version: SNAPSHOT_VERSION,
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        sessions,
    }
}

/// Rebuilds a manager from a snapshot.
///
/// A session that was explicitly stopped is not restored, and no playback
/// task is attached: a restart resumes state, never audio.
pub fn restore_snapshot(snapshot: SessionSnapshot) -> NexoraResult<SessionManager> {
    restore_snapshot_with_ttl(snapshot, None)
}

/// Rebuilds a manager from a snapshot, dropping sessions that are too old.
///
/// A lifetime of `None` restores every session. With a lifetime, a session
/// whose last change is older than the lifetime is dropped.
pub fn restore_snapshot_with_ttl(
    snapshot: SessionSnapshot,
    lifetime: Option<Duration>,
) -> NexoraResult<SessionManager> {
    validate_snapshot_version(&snapshot)?;
    let restored = SessionManager::new();
    let now = TimestampMs::now().as_millis();
    for entry in snapshot.sessions {
        if entry.status == "stopped" {
            continue;
        }
        if let Some(lifetime) = lifetime {
            let age_ms = now.saturating_sub(entry.updated_at_ms);
            if age_ms > lifetime.as_millis() as u64 {
                continue;
            }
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
            .collect::<NexoraResult<VecDeque<_>>>()?;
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
            queue,
            output: entry.output,
            playback: None,
            audio_out: None,
            playback_task: None,
            updated_at_ms: entry.updated_at_ms,
            track_length_ms: entry.track_length_ms,
        };
        restored
            .sessions
            .try_write()
            .map_err(|_| NexoraError::service("session state is busy"))?
            .insert(session_id, record);
    }
    Ok(restored)
}

fn validate_snapshot_version(snapshot: &SessionSnapshot) -> NexoraResult<()> {
    if snapshot.version > SNAPSHOT_VERSION || snapshot.schema_version > SNAPSHOT_SCHEMA_VERSION {
        return Err(NexoraError::invalid_input(
            "the session snapshot was written by a newer version",
        ));
    }
    Ok(())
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

/// Best-effort directory fsync. File data is always fsynced before the rename.
async fn sync_parent_dir(directory: &Path) {
    let directory = directory.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(directory)?;
        file.sync_all()
    })
    .await;
}

/// Writes and fsyncs the temp file on a blocking worker.
async fn write_and_sync(target: &Path, bytes: &[u8]) -> NexoraResult<()> {
    let target = target.to_path_buf();
    let content = bytes.to_vec();
    let result = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)?;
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

/// Reads a snapshot, falling back to the previous valid generation when the
/// main file is missing, truncated, corrupt, or carries an unsupported schema.
pub async fn load_from_file(path: &Path) -> NexoraResult<SessionManager> {
    load_from_file_with_ttl(path, None).await
}

/// Reads a snapshot, dropping sessions that are older than the lifetime.
pub async fn load_from_file_with_ttl(
    path: &Path,
    lifetime: Option<Duration>,
) -> NexoraResult<SessionManager> {
    if let Ok(bytes) = tokio::fs::read(path).await
        && let Ok(candidate) = serde_json::from_slice::<SessionSnapshot>(&bytes)
    {
        validate_snapshot_version(&candidate)?;
        return restore_snapshot_with_ttl(candidate, lifetime);
    }

    let backup = backup_path(path);
    let bytes = tokio::fs::read(&backup)
        .await
        .map_err(|error| NexoraError::io_with_source("session snapshot cannot be read", error))?;
    let snapshot: SessionSnapshot = serde_json::from_slice(&bytes)
        .map_err(|_| NexoraError::invalid_input("session snapshot is not valid JSON"))?;
    validate_snapshot_version(&snapshot)?;
    restore_snapshot_with_ttl(snapshot, lifetime)
}

//! Crash recovery journal persistence under `%APPDATA%\Renamify\recovery_journal.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::core::error::CoreError;
use crate::core::path_utils::{
    atomic_write_json, path_exists_verbatim, rename_no_replace, to_extended_length_path,
};

/// Filename used inside the Renamify application data directory.
pub const RECOVERY_JOURNAL_FILE_NAME: &str = "recovery_journal.json";

/// Identifies whether a batch is a forward rename or an undo operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BatchKind {
    Rename,
    Undo,
}

/// Single file mapping recorded in `recovery_journal.json` before Pass 1 begins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryEntry {
    pub original_path: PathBuf,
    pub temp_path: PathBuf,
    pub target_path: PathBuf,
}

/// Persisted crash-recovery journal written atomically once immediately before Pass 1 starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryJournal {
    pub batch_id: String,
    pub kind: BatchKind,
    pub created_at: String,
    pub entries: Vec<RecoveryEntry>,
}

impl RecoveryJournal {
    /// Creates a new recovery journal timestamped in UTC RFC 3339 format.
    pub fn new(batch_id: String, kind: BatchKind, entries: Vec<RecoveryEntry>) -> Self {
        Self {
            batch_id,
            kind,
            created_at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
            entries,
        }
    }
}

/// Result of inspecting `recovery_journal.json` on startup or manual check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryStatus {
    pub has_pending_recovery: bool,
    pub journal_corrupted: bool,
    pub batch_id: Option<String>,
    pub created_at: Option<String>,
    pub total_entries: usize,
    pub remaining_temp_files: Vec<RecoveryEntry>,
}

impl RecoveryStatus {
    fn clean() -> Self {
        Self {
            has_pending_recovery: false,
            journal_corrupted: false,
            batch_id: None,
            created_at: None,
            total_entries: 0,
            remaining_temp_files: Vec::new(),
        }
    }
}

/// Single item that could not be restored during crash recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryFailure {
    pub original_path: PathBuf,
    pub reason: String,
}

/// Summary returned after attempting to recover an interrupted batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReport {
    pub restored_count: usize,
    pub already_resolved_count: usize,
    pub failed_items: Vec<RecoveryFailure>,
    pub journal_cleaned: bool,
}

/// Returns the full path to `recovery_journal.json` inside `data_dir`.
pub fn journal_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join(RECOVERY_JOURNAL_FILE_NAME)
}

/// Atomically writes `recovery_journal.json` inside `data_dir`.
pub fn write_journal(data_dir: &Path, journal: &RecoveryJournal) -> Result<(), CoreError> {
    atomic_write_json(data_dir, RECOVERY_JOURNAL_FILE_NAME, journal)
}

/// Deletes `recovery_journal.json` if it exists; succeeds cleanly if already absent.
pub fn delete_journal(data_dir: &Path) -> Result<(), CoreError> {
    let path = journal_file_path(data_dir);
    let ext_path = to_extended_length_path(&path);
    match fs::remove_file(&ext_path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CoreError::Io {
            path: path.display().to_string(),
            source,
        }),
    }
}

/// Deletes `recovery_journal.json` when `unresolved_entries` is empty; otherwise atomically
/// rewrites the journal so only unresolved `tmp_*` entries remain tracked.
pub fn update_or_delete_journal(
    data_dir: &Path,
    original_journal: &RecoveryJournal,
    unresolved_entries: Vec<RecoveryEntry>,
) -> Result<(), CoreError> {
    if unresolved_entries.is_empty() {
        return delete_journal(data_dir);
    }

    let trimmed = RecoveryJournal {
        batch_id: original_journal.batch_id.clone(),
        kind: original_journal.kind,
        created_at: original_journal.created_at.clone(),
        entries: unresolved_entries,
    };
    write_journal(data_dir, &trimmed)
}

/// Inspects `recovery_journal.json` and checks which recorded `tmp_*` files actually remain on disk.
///
/// - If no journal exists, reports a clean status.
/// - If the journal exists but is corrupted JSON, reports `journal_corrupted: true` without panicking.
/// - If a valid journal has zero remaining `tmp_*` files on disk, automatically cleans up the stale
///   journal file and reports a clean status.
pub fn check_recovery_journal(data_dir: &Path) -> Result<RecoveryStatus, CoreError> {
    let path = journal_file_path(data_dir);
    let ext_path = to_extended_length_path(&path);

    let bytes = match fs::read(&ext_path) {
        Ok(b) => b,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(RecoveryStatus::clean()),
        Err(source) => {
            return Err(CoreError::Io {
                path: path.display().to_string(),
                source,
            });
        }
    };

    let journal = match serde_json::from_slice::<RecoveryJournal>(&bytes) {
        Ok(j) => j,
        Err(_) => {
            return Ok(RecoveryStatus {
                has_pending_recovery: false,
                journal_corrupted: true,
                batch_id: None,
                created_at: None,
                total_entries: 0,
                remaining_temp_files: Vec::new(),
            });
        }
    };

    let mut remaining_temp_files = Vec::new();
    for entry in &journal.entries {
        // Conservatively treat unreadable temp paths as still present so we never auto-delete
        // a journal while a removable/network volume is temporarily unreachable.
        let still_exists = path_exists_verbatim(&entry.temp_path).unwrap_or(true);
        if still_exists {
            remaining_temp_files.push(entry.clone());
        }
    }

    if remaining_temp_files.is_empty() {
        delete_journal(data_dir)?;
        return Ok(RecoveryStatus::clean());
    }

    Ok(RecoveryStatus {
        has_pending_recovery: true,
        journal_corrupted: false,
        batch_id: Some(journal.batch_id),
        created_at: Some(journal.created_at),
        total_entries: journal.entries.len(),
        remaining_temp_files,
    })
}

/// Restores all remaining `tmp_*` files recorded in `recovery_journal.json` back to their
/// `original_path` using atomic no-replace renaming (never overwriting an existing file at
/// `original_path`).
///
/// Deletes `recovery_journal.json` once every remaining `tmp_*` file has been resolved;
/// otherwise retains only unresolved entries in the journal.
pub fn recover_interrupted_batch(data_dir: &Path) -> Result<RecoveryReport, CoreError> {
    let path = journal_file_path(data_dir);
    let ext_path = to_extended_length_path(&path);

    let bytes = match fs::read(&ext_path) {
        Ok(b) => b,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(RecoveryReport {
                restored_count: 0,
                already_resolved_count: 0,
                failed_items: Vec::new(),
                journal_cleaned: true,
            });
        }
        Err(source) => {
            return Err(CoreError::Io {
                path: path.display().to_string(),
                source,
            });
        }
    };

    let journal = serde_json::from_slice::<RecoveryJournal>(&bytes).map_err(|err| {
        CoreError::Serialization {
            path: path.display().to_string(),
            message: err.to_string(),
        }
    })?;

    let mut restored_count = 0usize;
    let mut already_resolved_count = 0usize;
    let mut failed_items = Vec::new();
    let mut unresolved_entries = Vec::new();

    for entry in &journal.entries {
        match path_exists_verbatim(&entry.temp_path) {
            Ok(false) => {
                already_resolved_count += 1;
                continue;
            }
            Err(err) => {
                failed_items.push(RecoveryFailure {
                    original_path: entry.original_path.clone(),
                    reason: err.to_string(),
                });
                unresolved_entries.push(entry.clone());
                continue;
            }
            Ok(true) => {}
        }

        match rename_no_replace(&entry.temp_path, &entry.original_path) {
            Ok(()) => {
                restored_count += 1;
            }
            Err(err) => {
                failed_items.push(RecoveryFailure {
                    original_path: entry.original_path.clone(),
                    reason: err.to_string(),
                });
                unresolved_entries.push(entry.clone());
            }
        }
    }

    let journal_cleaned = unresolved_entries.is_empty();
    update_or_delete_journal(data_dir, &journal, unresolved_entries)?;

    Ok(RecoveryReport {
        restored_count,
        already_resolved_count,
        failed_items,
        journal_cleaned,
    })
}

/// Explicitly removes `recovery_journal.json` (for example, to dismiss a corrupted or manually
/// resolved journal).
pub fn dismiss_recovery_journal(data_dir: &Path) -> Result<(), CoreError> {
    delete_journal(data_dir)
}

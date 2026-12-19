//! Single-level in-memory Undo store and two-phase inverse rename execution.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::core::error::CoreError;
use crate::core::executor::{
    execute_operations, ExecutionEvent, ExecutionHooks, ExecutionOutcome, NoopHooks,
    PendingOperation, RenamedPair,
};
use crate::core::recovery::BatchKind;

/// In-memory record of the last executed batch's successfully renamed files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoBatch {
    pub batch_id: String,
    pub completed_at: String,
    pub pairs: Vec<RenamedPair>,
}

/// Lightweight status summary returned by `get_undo_availability`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoAvailability {
    pub available: bool,
    pub batch_id: Option<String>,
    pub file_count: usize,
    pub completed_at: Option<String>,
}

/// Thread-safe single-level Undo store kept in memory for the current application session.
#[derive(Debug, Default)]
pub struct UndoStore {
    inner: Mutex<Option<UndoBatch>>,
}

impl UndoStore {
    /// Creates an empty Undo store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the stored Undo batch with the results of the most recently executed rename batch.
    ///
    /// Undo is only available when the last batch successfully renamed at least one file.
    pub fn record_batch(&self, batch_id: String, pairs: Vec<RenamedPair>) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if pairs.is_empty() {
            *guard = None;
        } else {
            *guard = Some(UndoBatch {
                batch_id,
                completed_at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
                pairs,
            });
        }
    }

    /// Returns the current Undo availability metadata without consuming the stored batch.
    pub fn availability(&self) -> UndoAvailability {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match guard.as_ref() {
            Some(batch) => UndoAvailability {
                available: true,
                batch_id: Some(batch.batch_id.clone()),
                file_count: batch.pairs.len(),
                completed_at: Some(batch.completed_at.clone()),
            },
            None => UndoAvailability {
                available: false,
                batch_id: None,
                file_count: 0,
                completed_at: None,
            },
        }
    }

    /// Clones the currently stored Undo batch without clearing it.
    pub fn peek_batch(&self) -> Option<UndoBatch> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.clone()
    }

    /// Clears the stored Undo batch.
    pub fn clear(&self) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }
}

/// Reverses a recorded [`UndoBatch`] through the same two-phase safe executor pipeline
/// (`current_target -> tmp_<uuid> -> original_path`) with `[UNDO]` log tags, cancellation
/// rollback, and Crash Recovery Journal protection.
pub fn execute_undo<F>(
    batch: &UndoBatch,
    data_dir: &Path,
    cancel_flag: &Arc<AtomicBool>,
    on_event: F,
) -> Result<ExecutionOutcome, CoreError>
where
    F: FnMut(ExecutionEvent),
{
    execute_undo_with_hooks(batch, data_dir, cancel_flag, on_event, NoopHooks)
}

/// Reverses a recorded [`UndoBatch`] with injectable [`ExecutionHooks`] for deterministic testing.
pub fn execute_undo_with_hooks<F, H>(
    batch: &UndoBatch,
    data_dir: &Path,
    cancel_flag: &Arc<AtomicBool>,
    on_event: F,
    hooks: H,
) -> Result<ExecutionOutcome, CoreError>
where
    F: FnMut(ExecutionEvent),
    H: ExecutionHooks,
{
    let mut inverse_ops = Vec::with_capacity(batch.pairs.len());

    for pair in &batch.pairs {
        let parent_dir = pair
            .target_path
            .parent()
            .or_else(|| pair.original_path.parent())
            .map(Path::to_path_buf)
            .ok_or_else(|| CoreError::InvalidPath {
                path: pair.target_path.display().to_string(),
                reason: "Missing parent directory for undo item".to_string(),
            })?;

        let current_name = pair
            .target_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidPath {
                path: pair.target_path.display().to_string(),
                reason: "Invalid UTF-8 filename for undo source".to_string(),
            })?
            .to_string();

        let original_name = pair
            .original_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidPath {
                path: pair.original_path.display().to_string(),
                reason: "Invalid UTF-8 filename for undo destination".to_string(),
            })?
            .to_string();

        inverse_ops.push(PendingOperation {
            parent_dir,
            original_path: pair.target_path.clone(),
            original_name: current_name,
            target_path: pair.original_path.clone(),
            target_name: original_name,
        });
    }

    execute_operations(
        BatchKind::Undo,
        batch.pairs.len(),
        inverse_ops,
        Vec::new(),
        0,
        0,
        data_dir,
        cancel_flag,
        on_event,
        hooks,
    )
}

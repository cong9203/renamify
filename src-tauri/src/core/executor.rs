//! Two-phase safe rename execution engine (`Original -> tmp_<uuid> -> Target`).

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::error::CoreError;
use crate::core::models::{PlanStatus, RenamePlan, SkipReason};
use crate::core::path_utils::{case_insensitive_key, path_exists_verbatim, rename_no_replace};
use crate::core::recovery::{
    update_or_delete_journal, write_journal, BatchKind, RecoveryEntry, RecoveryJournal,
};

/// Current lifecycle phase of a rename or undo execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionPhase {
    Preparing,
    PassOne,
    PassTwo,
    RollingBack,
    Completed,
    Cancelled,
}

/// Exact locked Activity Log tags emitted by the executor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogTag {
    #[serde(rename = "[RENAMED]")]
    Renamed,
    #[serde(rename = "[SKIPPED]")]
    Skipped,
    #[serde(rename = "[FAILED]")]
    Failed,
    #[serde(rename = "[COMPLETED]")]
    Completed,
    #[serde(rename = "[UNDO]")]
    Undo,
}

impl LogTag {
    /// Returns the exact locked bracketed tag text.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Renamed => "[RENAMED]",
            Self::Skipped => "[SKIPPED]",
            Self::Failed => "[FAILED]",
            Self::Completed => "[COMPLETED]",
            Self::Undo => "[UNDO]",
        }
    }
}

/// Monotonic progress update streamed during execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionProgress {
    /// Number of pending items that have reached their final state (never decreases).
    pub processed: usize,
    /// Total number of pending items in the active batch.
    pub total: usize,
    /// Smooth percentage in `0..=100` (`0..=50` across Pass 1, `50..=100` across Pass 2).
    pub percentage: u8,
    pub phase: ExecutionPhase,
}

/// Timestamped Activity Log entry streamed to the UI.
///
/// Temp filenames (`tmp_<uuid>`) are strictly forbidden in every field of this struct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityLogEntry {
    pub timestamp: String,
    pub tag: LogTag,
    pub message: String,
    pub original_name: Option<String>,
    pub target_name: Option<String>,
}

/// Streaming event emitted via an injectable callback (bridged to `tauri::ipc::Channel`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum ExecutionEvent {
    Progress(ExecutionProgress),
    Log(ActivityLogEntry),
}

/// A single successfully renamed `(original_path -> target_path)` pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenamedPair {
    pub original_path: PathBuf,
    pub target_path: PathBuf,
}

/// Summary returned to IPC callers once a rename or undo execution finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionSummary {
    pub batch_id: String,
    pub kind: BatchKind,
    pub total_planned: usize,
    pub renamed_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub rolled_back_count: usize,
    pub unresolved_count: usize,
    pub cancelled: bool,
    pub undo_available: bool,
}

/// Full core execution output including the successfully renamed pairs for Undo tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOutcome {
    pub summary: ExecutionSummary,
    pub succeeded_pairs: Vec<RenamedPair>,
}

/// Optional lifecycle hooks used by integration tests to inject deterministic filesystem faults
/// or mid-batch cancellations without flaky sleep/timing dependencies.
pub trait ExecutionHooks {
    fn on_before_pass1_item(&mut self, _index: usize, _original_path: &Path) {}
    fn on_before_pass2_item(&mut self, _index: usize, _original_path: &Path, _target_path: &Path) {}
}

/// Default zero-cost no-op hooks used in production execution.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopHooks;

impl ExecutionHooks for NoopHooks {}

/// Internal pending rename operation shared by forward rename and undo pipelines.
#[derive(Debug, Clone)]
pub(crate) struct PendingOperation {
    pub parent_dir: PathBuf,
    pub original_path: PathBuf,
    pub original_name: String,
    pub target_path: PathBuf,
    pub target_name: String,
}

/// Executes a [`RenamePlan`] using strict two-phase renaming (`Original -> tmp_<uuid> -> Target`).
pub fn execute_plan<F>(
    plan: &RenamePlan,
    data_dir: &Path,
    cancel_flag: &Arc<AtomicBool>,
    on_event: F,
) -> Result<ExecutionOutcome, CoreError>
where
    F: FnMut(ExecutionEvent),
{
    execute_plan_with_hooks(plan, data_dir, cancel_flag, on_event, NoopHooks)
}

/// Executes a [`RenamePlan`] with injectable [`ExecutionHooks`] for deterministic testing.
pub fn execute_plan_with_hooks<F, H>(
    plan: &RenamePlan,
    data_dir: &Path,
    cancel_flag: &Arc<AtomicBool>,
    on_event: F,
    hooks: H,
) -> Result<ExecutionOutcome, CoreError>
where
    F: FnMut(ExecutionEvent),
    H: ExecutionHooks,
{
    let mut pending_ops = Vec::new();
    let mut pre_logs = Vec::new();
    let mut skipped_count = 0usize;
    let mut pre_failed_count = 0usize;

    for item in &plan.items {
        match &item.status {
            PlanStatus::Pending => {
                pending_ops.push(PendingOperation {
                    parent_dir: item.parent_dir.clone(),
                    original_path: item.original_path.clone(),
                    original_name: item.original_name.clone(),
                    target_path: item.target_path.clone(),
                    target_name: item.target_name.clone(),
                });
            }
            PlanStatus::Skipped(SkipReason::NoOp) => {
                skipped_count += 1;
                pre_logs.push(make_log(
                    LogTag::Skipped,
                    format!("{} (unchanged)", item.original_name),
                    Some(item.original_name.clone()),
                    Some(item.target_name.clone()),
                ));
            }
            PlanStatus::Skipped(SkipReason::Collision) => {
                skipped_count += 1;
                pre_logs.push(make_log(
                    LogTag::Skipped,
                    format!("{} -> {} (collision)", item.original_name, item.target_name),
                    Some(item.original_name.clone()),
                    Some(item.target_name.clone()),
                ));
            }
            PlanStatus::Invalid(err) => {
                pre_failed_count += 1;
                pre_logs.push(make_log(
                    LogTag::Failed,
                    format!("{} ({err})", item.original_name),
                    Some(item.original_name.clone()),
                    Some(item.target_name.clone()),
                ));
            }
        }
    }

    execute_operations(
        BatchKind::Rename,
        plan.items.len(),
        pending_ops,
        pre_logs,
        skipped_count,
        pre_failed_count,
        data_dir,
        cancel_flag,
        on_event,
        hooks,
    )
}

/// Core two-phase execution pipeline shared between forward renames (`executor`) and `undo`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_operations<F, H>(
    kind: BatchKind,
    total_planned: usize,
    pending_ops: Vec<PendingOperation>,
    pre_logs: Vec<ActivityLogEntry>,
    skipped_count: usize,
    pre_failed_count: usize,
    data_dir: &Path,
    cancel_flag: &Arc<AtomicBool>,
    mut on_event: F,
    mut hooks: H,
) -> Result<ExecutionOutcome, CoreError>
where
    F: FnMut(ExecutionEvent),
    H: ExecutionHooks,
{
    let batch_id = Uuid::new_v4().to_string();
    let success_tag = match kind {
        BatchKind::Rename => LogTag::Renamed,
        BatchKind::Undo => LogTag::Undo,
    };

    // Emit all pre-classified Skipped / Invalid logs first so the Activity Log reflects the batch.
    for entry in pre_logs {
        on_event(ExecutionEvent::Log(entry));
    }

    let pending_total = pending_ops.len();

    // Zero-pending-items guard: never write a journal and never divide by zero.
    if pending_total == 0 {
        on_event(ExecutionEvent::Progress(ExecutionProgress {
            processed: 0,
            total: 0,
            percentage: 100,
            phase: ExecutionPhase::Completed,
        }));
        on_event(ExecutionEvent::Log(make_log(
            LogTag::Completed,
            format_completed_message(kind, 0, skipped_count, pre_failed_count, 0, false),
            None,
            None,
        )));

        return Ok(ExecutionOutcome {
            summary: ExecutionSummary {
                batch_id,
                kind,
                total_planned,
                renamed_count: 0,
                skipped_count,
                failed_count: pre_failed_count,
                rolled_back_count: 0,
                unresolved_count: 0,
                cancelled: false,
                undo_available: false,
            },
            succeeded_pairs: Vec::new(),
        });
    }

    let mut processed = 0usize;
    let mut last_percentage = 0u8;
    let mut failed_count = pre_failed_count;
    let mut renamed_count = 0usize;
    let mut rolled_back_count = 0usize;
    let mut succeeded_pairs: Vec<RenamedPair> = Vec::new();
    let mut unresolved_entries: Vec<RecoveryEntry> = Vec::new();

    // Honor pre-existing cancellation before touching disk or writing a journal.
    if cancel_flag.load(Ordering::SeqCst) {
        emit_progress(
            &mut on_event,
            processed,
            pending_total,
            100,
            ExecutionPhase::Cancelled,
            &mut last_percentage,
        );
        on_event(ExecutionEvent::Log(make_log(
            LogTag::Completed,
            format_completed_message(kind, 0, skipped_count, failed_count, 0, true),
            None,
            None,
        )));

        return Ok(ExecutionOutcome {
            summary: ExecutionSummary {
                batch_id,
                kind,
                total_planned,
                renamed_count: 0,
                skipped_count,
                failed_count,
                rolled_back_count: 0,
                unresolved_count: 0,
                cancelled: true,
                undo_available: false,
            },
            succeeded_pairs,
        });
    }

    emit_progress(
        &mut on_event,
        processed,
        pending_total,
        0,
        ExecutionPhase::Preparing,
        &mut last_percentage,
    );

    // Allocate unique `tmp_<uuid>` paths in each file's own parent folder.
    let mut used_temp_keys: HashSet<String> = HashSet::with_capacity(pending_total);
    let mut entries: Vec<RecoveryEntry> = Vec::with_capacity(pending_total);

    for op in &pending_ops {
        let temp_path = allocate_unique_temp_path(&op.parent_dir, &mut used_temp_keys)?;
        entries.push(RecoveryEntry {
            original_path: op.original_path.clone(),
            temp_path,
            target_path: op.target_path.clone(),
        });
    }

    // Write recovery_journal.json atomically ONCE immediately before Pass 1 starts.
    let journal = RecoveryJournal::new(batch_id.clone(), kind, entries);
    write_journal(data_dir, &journal)?;

    // Pass 1: Original -> tmp_<uuid>
    let mut moved_to_temp: Vec<usize> = Vec::with_capacity(pending_total);
    let mut cancelled = false;

    for (idx, op) in pending_ops.iter().enumerate() {
        hooks.on_before_pass1_item(idx, &op.original_path);

        if cancel_flag.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }

        let temp_path = &journal.entries[idx].temp_path;
        match rename_no_replace(&op.original_path, temp_path) {
            Ok(()) => {
                moved_to_temp.push(idx);
            }
            Err(err) => {
                failed_count += 1;
                processed += 1;
                on_event(ExecutionEvent::Log(make_log(
                    LogTag::Failed,
                    format!(
                        "Failed to rename '{}': {}",
                        op.original_name,
                        format_safe_io_error(&err)
                    ),
                    Some(op.original_name.clone()),
                    Some(op.target_name.clone()),
                )));
            }
        }

        let pct = (((idx + 1) * 50) / pending_total) as u8;
        emit_progress(
            &mut on_event,
            processed,
            pending_total,
            pct,
            ExecutionPhase::PassOne,
            &mut last_percentage,
        );
    }

    // Re-check cancellation right after Pass 1 completes before committing any Pass 2 moves.
    if !cancelled && cancel_flag.load(Ordering::SeqCst) {
        cancelled = true;
    }

    if cancelled {
        rollback_temp_items(
            &moved_to_temp,
            &pending_ops,
            &journal,
            pending_total,
            &mut processed,
            &mut last_percentage,
            &mut rolled_back_count,
            &mut failed_count,
            &mut unresolved_entries,
            &mut on_event,
        );
    } else if !moved_to_temp.is_empty() {
        // Pass 2: tmp_<uuid> -> Target
        let moved_total = moved_to_temp.len();

        for (pos, &idx) in moved_to_temp.iter().enumerate() {
            let op = &pending_ops[idx];
            hooks.on_before_pass2_item(idx, &op.original_path, &op.target_path);

            if cancel_flag.load(Ordering::SeqCst) {
                cancelled = true;
                let remaining = &moved_to_temp[pos..];
                rollback_temp_items(
                    remaining,
                    &pending_ops,
                    &journal,
                    pending_total,
                    &mut processed,
                    &mut last_percentage,
                    &mut rolled_back_count,
                    &mut failed_count,
                    &mut unresolved_entries,
                    &mut on_event,
                );
                break;
            }

            let entry = &journal.entries[idx];
            match rename_no_replace(&entry.temp_path, &op.target_path) {
                Ok(()) => {
                    renamed_count += 1;
                    processed += 1;
                    succeeded_pairs.push(RenamedPair {
                        original_path: op.original_path.clone(),
                        target_path: op.target_path.clone(),
                    });
                    on_event(ExecutionEvent::Log(make_log(
                        success_tag,
                        format!("{} -> {}", op.original_name, op.target_name),
                        Some(op.original_name.clone()),
                        Some(op.target_name.clone()),
                    )));
                }
                Err(pass2_err) => {
                    failed_count += 1;
                    processed += 1;
                    let pass2_reason = format_safe_io_error(&pass2_err);

                    // Best-effort per-file rollback from tmp_<uuid> back to Original.
                    match rename_no_replace(&entry.temp_path, &op.original_path) {
                        Ok(()) => {
                            rolled_back_count += 1;
                            on_event(ExecutionEvent::Log(make_log(
                                LogTag::Failed,
                                format!(
                                    "Failed to rename '{}' -> '{}' ({pass2_reason}); original file restored",
                                    op.original_name, op.target_name
                                ),
                                Some(op.original_name.clone()),
                                Some(op.target_name.clone()),
                            )));
                        }
                        Err(rollback_err) => {
                            unresolved_entries.push(entry.clone());
                            let rollback_reason = format_safe_io_error(&rollback_err);
                            on_event(ExecutionEvent::Log(make_log(
                                LogTag::Failed,
                                format!(
                                    "Failed to rename '{}' -> '{}' ({pass2_reason}); rollback also failed ({rollback_reason})",
                                    op.original_name, op.target_name
                                ),
                                Some(op.original_name.clone()),
                                Some(op.target_name.clone()),
                            )));
                        }
                    }
                }
            }

            let pct = (50 + ((pos + 1) * 50) / moved_total) as u8;
            emit_progress(
                &mut on_event,
                processed,
                pending_total,
                pct,
                ExecutionPhase::PassTwo,
                &mut last_percentage,
            );
        }
    }

    let unresolved_count = unresolved_entries.len();
    update_or_delete_journal(data_dir, &journal, unresolved_entries)?;

    let final_phase = if cancelled {
        ExecutionPhase::Cancelled
    } else {
        ExecutionPhase::Completed
    };
    emit_progress(
        &mut on_event,
        processed,
        pending_total,
        100,
        final_phase,
        &mut last_percentage,
    );
    on_event(ExecutionEvent::Log(make_log(
        LogTag::Completed,
        format_completed_message(
            kind,
            renamed_count,
            skipped_count,
            failed_count,
            rolled_back_count,
            cancelled,
        ),
        None,
        None,
    )));

    let undo_available = matches!(kind, BatchKind::Rename) && !succeeded_pairs.is_empty();

    Ok(ExecutionOutcome {
        summary: ExecutionSummary {
            batch_id,
            kind,
            total_planned,
            renamed_count,
            skipped_count,
            failed_count,
            rolled_back_count,
            unresolved_count,
            cancelled,
            undo_available,
        },
        succeeded_pairs,
    })
}

/// Rolls back a slice of indices currently sitting at `tmp_<uuid>` back to their original paths.
#[allow(clippy::too_many_arguments)]
fn rollback_temp_items<F>(
    indices: &[usize],
    pending_ops: &[PendingOperation],
    journal: &RecoveryJournal,
    pending_total: usize,
    processed: &mut usize,
    last_percentage: &mut u8,
    rolled_back_count: &mut usize,
    failed_count: &mut usize,
    unresolved_entries: &mut Vec<RecoveryEntry>,
    on_event: &mut F,
) where
    F: FnMut(ExecutionEvent),
{
    emit_progress(
        on_event,
        *processed,
        pending_total,
        *last_percentage,
        ExecutionPhase::RollingBack,
        last_percentage,
    );

    for &idx in indices.iter().rev() {
        let op = &pending_ops[idx];
        let entry = &journal.entries[idx];

        match rename_no_replace(&entry.temp_path, &op.original_path) {
            Ok(()) => {
                *rolled_back_count += 1;
            }
            Err(err) => {
                *failed_count += 1;
                unresolved_entries.push(entry.clone());
                on_event(ExecutionEvent::Log(make_log(
                    LogTag::Failed,
                    format!(
                        "Failed to roll back '{}': {}",
                        op.original_name,
                        format_safe_io_error(&err)
                    ),
                    Some(op.original_name.clone()),
                    Some(op.target_name.clone()),
                )));
            }
        }

        emit_progress(
            on_event,
            *processed,
            pending_total,
            *last_percentage,
            ExecutionPhase::RollingBack,
            last_percentage,
        );
    }
}

/// Allocates a collision-free `tmp_<uuid>` path inside `parent_dir`.
fn allocate_unique_temp_path(
    parent_dir: &Path,
    used_temp_keys: &mut HashSet<String>,
) -> Result<PathBuf, CoreError> {
    loop {
        let candidate = parent_dir.join(format!("tmp_{}", Uuid::new_v4()));
        let key = case_insensitive_key(&candidate.to_string_lossy());
        if used_temp_keys.contains(&key) {
            continue;
        }
        let exists = path_exists_verbatim(&candidate).map_err(|source| CoreError::Io {
            path: parent_dir.display().to_string(),
            source,
        })?;
        if !exists {
            used_temp_keys.insert(key);
            return Ok(candidate);
        }
    }
}

fn emit_progress<F>(
    on_event: &mut F,
    processed: usize,
    total: usize,
    percentage: u8,
    phase: ExecutionPhase,
    last_percentage: &mut u8,
) where
    F: FnMut(ExecutionEvent),
{
    let monotonic_pct = percentage.max(*last_percentage).min(100);
    *last_percentage = monotonic_pct;
    on_event(ExecutionEvent::Progress(ExecutionProgress {
        processed,
        total,
        percentage: monotonic_pct,
        phase,
    }));
}

fn make_log(
    tag: LogTag,
    message: String,
    original_name: Option<String>,
    target_name: Option<String>,
) -> ActivityLogEntry {
    ActivityLogEntry {
        timestamp: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        tag,
        message,
        original_name,
        target_name,
    }
}

/// Formats an `io::Error` for UI Activity Logs while strictly preventing any `tmp_` leak.
fn format_safe_io_error(err: &io::Error) -> String {
    let raw = err.to_string();
    if raw.to_ascii_lowercase().contains("tmp_") {
        format!("{:?}", err.kind())
    } else {
        raw
    }
}

fn format_completed_message(
    kind: BatchKind,
    renamed_count: usize,
    skipped_count: usize,
    failed_count: usize,
    rolled_back_count: usize,
    cancelled: bool,
) -> String {
    let verb = match kind {
        BatchKind::Rename => "renamed",
        BatchKind::Undo => "restored",
    };

    if cancelled {
        format!(
            "Operation cancelled: {renamed_count} {verb}, {rolled_back_count} rolled back, {skipped_count} skipped, {failed_count} failed"
        )
    } else if rolled_back_count > 0 {
        format!(
            "Batch finished: {renamed_count} {verb}, {skipped_count} skipped, {failed_count} failed ({rolled_back_count} rolled back)"
        )
    } else {
        format!(
            "Batch finished: {renamed_count} {verb}, {skipped_count} skipped, {failed_count} failed"
        )
    }
}

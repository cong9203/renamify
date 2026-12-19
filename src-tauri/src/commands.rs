//! Typed Tauri v2 IPC commands, execution locking, and event streaming bridge.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::State;

use crate::core::error::CoreError;
use crate::core::executor::{execute_plan, ExecutionEvent, ExecutionSummary};
use crate::core::models::{
    FileFilter, PlannerSettings, RenameMode, RenamePlan, ScanOptions, ScanResult, ScannedFile,
};
use crate::core::planner;
use crate::core::recovery::{self, RecoveryReport, RecoveryStatus};
use crate::core::scanner;
use crate::core::settings::{self, AppSettings};
use crate::core::undo::{execute_undo, UndoAvailability, UndoStore};

/// RAII guard that holds `AppState::is_busy` for the lifetime of a mutating or recovery operation
/// and guarantees lock release and cancel-flag cleanup on drop.
#[derive(Debug)]
pub struct BusyGuard {
    is_busy: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.cancel_flag.store(false, Ordering::SeqCst);
        self.is_busy.store(false, Ordering::SeqCst);
    }
}

/// Shared managed Tauri state enforcing single-operation locking, cooperative cancellation,
/// session Undo storage, and injectable data directory resolution.
#[derive(Debug)]
pub struct AppState {
    pub is_busy: Arc<AtomicBool>,
    pub cancel_flag: Arc<AtomicBool>,
    pub undo_store: Arc<UndoStore>,
    pub data_dir: PathBuf,
}

impl AppState {
    /// Creates an `AppState` backed by a specific persistent data directory.
    pub fn with_data_dir(data_dir: PathBuf) -> Self {
        Self {
            is_busy: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            undo_store: Arc::new(UndoStore::new()),
            data_dir,
        }
    }

    /// Creates an `AppState` backed by `%APPDATA%\Renamify\` (falling back to a temp directory
    /// only if environment variables are completely unavailable).
    pub fn from_default_data_dir() -> Self {
        let data_dir =
            settings::default_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("Renamify"));
        Self::with_data_dir(data_dir)
    }

    /// Attempts to acquire the exclusive execution lock, resetting `cancel_flag` immediately after
    /// acquisition and before any worker thread is spawned.
    pub fn try_acquire_busy(&self) -> Result<BusyGuard, CoreError> {
        self.is_busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| CoreError::OperationInProgress)?;

        self.cancel_flag.store(false, Ordering::SeqCst);

        Ok(BusyGuard {
            is_busy: Arc::clone(&self.is_busy),
            cancel_flag: Arc::clone(&self.cancel_flag),
        })
    }

    /// Signals cooperative cancellation ONLY while an operation is actively running, preventing
    /// a late cancel from leaking into a subsequent batch.
    pub fn request_cancel(&self) -> bool {
        if !self.is_busy.load(Ordering::SeqCst) {
            return false;
        }

        self.cancel_flag.store(true, Ordering::SeqCst);
        if !self.is_busy.load(Ordering::SeqCst) {
            self.cancel_flag.store(false, Ordering::SeqCst);
            return false;
        }

        true
    }
}

/// Request payload for `preview_plan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewPlanRequest {
    pub files: Vec<ScannedFile>,
    pub siblings_by_dir: BTreeMap<PathBuf, Vec<String>>,
    #[serde(default)]
    pub filter: Option<FileFilter>,
    pub mode: RenameMode,
    pub settings: PlannerSettings,
}

/// Scans a target directory off the main UI thread.
#[tauri::command]
pub async fn scan_directory(options: ScanOptions) -> Result<ScanResult, CoreError> {
    tauri::async_runtime::spawn_blocking(move || scanner::scan_directory(&options))
        .await
        .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Applies shared filtering and computes a deterministic rename plan off the main UI thread.
#[tauri::command]
pub async fn preview_plan(request: PreviewPlanRequest) -> Result<RenamePlan, CoreError> {
    tauri::async_runtime::spawn_blocking(move || {
        let filtered = match &request.filter {
            Some(filter) => scanner::apply_filter(&request.files, filter),
            None => request.files,
        };
        planner::build_plan(
            &filtered,
            &request.siblings_by_dir,
            &request.mode,
            &request.settings,
        )
    })
    .await
    .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Executes a rename plan using strict two-phase renaming off the main UI thread, streaming
/// progress and Activity Log events via `tauri::ipc::Channel`.
#[tauri::command]
pub async fn start_rename(
    plan: RenamePlan,
    on_event: Channel<ExecutionEvent>,
    state: State<'_, AppState>,
) -> Result<ExecutionSummary, CoreError> {
    let busy_guard = state.try_acquire_busy()?;
    state.cancel_flag.store(false, Ordering::SeqCst);

    let cancel_flag = Arc::clone(&state.cancel_flag);
    let undo_store = Arc::clone(&state.undo_store);
    let data_dir = state.data_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = busy_guard;
        let mut outcome = execute_plan(&plan, &data_dir, &cancel_flag, |event| {
            let _ = on_event.send(event);
        })?;

        undo_store.record_batch(outcome.summary.batch_id.clone(), outcome.succeeded_pairs);
        outcome.summary.undo_available = undo_store.availability().available;
        Ok(outcome.summary)
    })
    .await
    .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Requests cooperative cancellation of the currently active rename or undo operation.
/// Returns `true` only if an operation was actively running.
#[tauri::command]
pub fn cancel_operation(state: State<'_, AppState>) -> bool {
    state.request_cancel()
}

/// Reverses the last completed rename batch through the same two-phase safe executor pipeline
/// off the main UI thread, streaming `[UNDO]` progress and log events via `tauri::ipc::Channel`.
///
/// Retains the stored `UndoBatch` if Undo finishes with zero files restored (for example,
/// cancelled in Pass 1 with full rollback); clears `UndoStore` once at least one file has been
/// restored in Pass 2.
#[tauri::command]
pub async fn undo_last_batch(
    on_event: Channel<ExecutionEvent>,
    state: State<'_, AppState>,
) -> Result<ExecutionSummary, CoreError> {
    let busy_guard = state.try_acquire_busy()?;
    let batch = state
        .undo_store
        .peek_batch()
        .ok_or(CoreError::NothingToUndo)?;
    state.cancel_flag.store(false, Ordering::SeqCst);

    let cancel_flag = Arc::clone(&state.cancel_flag);
    let undo_store = Arc::clone(&state.undo_store);
    let data_dir = state.data_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = busy_guard;
        let mut outcome = execute_undo(&batch, &data_dir, &cancel_flag, |event| {
            let _ = on_event.send(event);
        })?;

        if !outcome.succeeded_pairs.is_empty() {
            undo_store.clear();
        }
        outcome.summary.undo_available = undo_store.availability().available;
        Ok(outcome.summary)
    })
    .await
    .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Returns whether a completed batch is currently available to undo.
#[tauri::command]
pub fn get_undo_availability(state: State<'_, AppState>) -> UndoAvailability {
    state.undo_store.availability()
}

/// Checks `recovery_journal.json` for leftover `tmp_*` files from an interrupted batch.
/// Guarded by `BusyGuard` so it can never inspect or clean up an active batch's journal.
#[tauri::command]
pub async fn check_recovery_journal(
    state: State<'_, AppState>,
) -> Result<RecoveryStatus, CoreError> {
    let busy_guard = state.try_acquire_busy()?;
    let data_dir = state.data_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = busy_guard;
        recovery::check_recovery_journal(&data_dir)
    })
    .await
    .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Restores leftover `tmp_*` files recorded in `recovery_journal.json` back to their original
/// paths off the main UI thread while holding `BusyGuard`.
#[tauri::command]
pub async fn recover_interrupted_batch(
    state: State<'_, AppState>,
) -> Result<RecoveryReport, CoreError> {
    let busy_guard = state.try_acquire_busy()?;
    let data_dir = state.data_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = busy_guard;
        recovery::recover_interrupted_batch(&data_dir)
    })
    .await
    .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Explicitly deletes `recovery_journal.json` while holding `BusyGuard`.
#[tauri::command]
pub async fn dismiss_recovery_journal(state: State<'_, AppState>) -> Result<(), CoreError> {
    let busy_guard = state.try_acquire_busy()?;
    let data_dir = state.data_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = busy_guard;
        recovery::dismiss_recovery_journal(&data_dir)
    })
    .await
    .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

/// Loads persisted application settings (falling back gracefully to defaults if missing/corrupt).
#[tauri::command]
pub async fn load_settings(state: State<'_, AppState>) -> Result<AppSettings, CoreError> {
    let data_dir = state.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || settings::load_settings(&data_dir))
        .await
        .map_err(|err| CoreError::TaskJoin(err.to_string()))
}

/// Atomically persists application settings to `%APPDATA%\Renamify\settings.json`.
#[tauri::command]
pub async fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<(), CoreError> {
    let data_dir = state.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || settings::save_settings(&data_dir, &settings))
        .await
        .map_err(|err| CoreError::TaskJoin(err.to_string()))?
}

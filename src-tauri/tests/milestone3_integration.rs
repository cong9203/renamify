//! Real Windows temporary-directory integration tests for Milestone 3.
//!
//! Every test runs strictly inside isolated `tempfile::TempDir` directories and never touches
//! real user folders or `%APPDATA%\Renamify\`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tempfile::TempDir;

use renamify_lib::commands::AppState;
use renamify_lib::core::error::CoreError;
use renamify_lib::core::executor::{
    execute_plan, execute_plan_with_hooks, ExecutionEvent, ExecutionHooks, ExecutionPhase, LogTag,
};
use renamify_lib::core::models::{
    CaseStyle, CollisionHandling, NumericScope, PlanStatus, PlannedItem, PlannerSettings,
    RandomSuffixCase, RenameMode, RenamePlan, ScanOptions,
};
use renamify_lib::core::planner::build_plan;
use renamify_lib::core::recovery::{
    check_recovery_journal, dismiss_recovery_journal, journal_file_path, recover_interrupted_batch,
    write_journal, BatchKind, RecoveryEntry, RecoveryJournal,
};
use renamify_lib::core::scanner::scan_directory;
use renamify_lib::core::settings::{
    load_settings, save_settings, settings_file_path, AccentColor, AppSettings, ThemePreference,
};
use renamify_lib::core::undo::{execute_undo, execute_undo_with_hooks, UndoStore};

/// Lists exact entry names on disk via `fs::read_dir` (preserving exact Windows case).
fn list_exact_names(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .expect("read_dir should succeed")
        .map(|entry| {
            entry
                .expect("dir entry should succeed")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// Asserts that zero `tmp_*` files remain on disk in `dir`.
fn assert_no_temp_files_on_disk(dir: &Path) {
    let names = list_exact_names(dir);
    for name in &names {
        assert!(
            !name.to_ascii_lowercase().starts_with("tmp_"),
            "unexpected leftover temp file on disk: {name}"
        );
    }
}

/// Asserts that `tmp_` never appears anywhere in any emitted Activity Log entry.
fn assert_no_temp_name_leaked(events: &[ExecutionEvent]) {
    for event in events {
        if let ExecutionEvent::Log(entry) = event {
            assert!(
                !entry.message.to_ascii_lowercase().contains("tmp_"),
                "temp filename leaked in Activity Log message: {}",
                entry.message
            );
            assert!(
                !entry.timestamp.to_ascii_lowercase().contains("tmp_"),
                "temp filename leaked in timestamp: {}",
                entry.timestamp
            );
            if let Some(orig) = &entry.original_name {
                assert!(
                    !orig.to_ascii_lowercase().contains("tmp_"),
                    "temp filename leaked in original_name: {orig}"
                );
            }
            if let Some(target) = &entry.target_name {
                assert!(
                    !target.to_ascii_lowercase().contains("tmp_"),
                    "temp filename leaked in target_name: {target}"
                );
            }
        }
    }
}

/// Asserts that `processed` and `percentage` are strictly monotonic non-decreasing across all
/// streamed `ExecutionEvent::Progress` updates.
fn assert_monotonic_progress(events: &[ExecutionEvent]) {
    let mut prev_processed = 0usize;
    let mut prev_pct = 0u8;
    let mut saw_progress = false;

    for event in events {
        if let ExecutionEvent::Progress(p) = event {
            saw_progress = true;
            assert!(
                p.processed >= prev_processed,
                "processed decreased from {prev_processed} to {} during {:?}",
                p.processed,
                p.phase
            );
            assert!(
                p.percentage >= prev_pct,
                "percentage decreased from {prev_pct} to {} during {:?}",
                p.percentage,
                p.phase
            );
            assert!(p.percentage <= 100, "percentage exceeded 100");
            assert!(
                p.processed <= p.total,
                "processed ({}) exceeded total ({})",
                p.processed,
                p.total
            );
            prev_processed = p.processed;
            prev_pct = p.percentage;
        }
    }

    assert!(saw_progress, "expected at least one Progress event");
    assert_eq!(prev_pct, 100, "final progress percentage should reach 100");
}

fn make_pending_item(dir: &Path, original: &str, target: &str) -> PlannedItem {
    PlannedItem {
        original_path: dir.join(original),
        parent_dir: dir.to_path_buf(),
        original_name: original.to_string(),
        target_name: target.to_string(),
        target_path: dir.join(target),
        status: PlanStatus::Pending,
        collision_resolved: false,
    }
}

fn make_pending_plan(items: Vec<PlannedItem>) -> RenamePlan {
    let pending_count = items.len();
    RenamePlan {
        items,
        pending_count,
        skipped_noop_count: 0,
        skipped_collision_count: 0,
        invalid_count: 0,
    }
}

#[test]
fn standard_two_pass_rename_batch_succeeds_without_temp_leak() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("alpha.beta.txt"), b"alpha-data").unwrap();
    fs::write(root.join("alpha_beta.txt"), b"collision-data").unwrap();
    fs::write(root.join("already clean.txt"), b"noop-data").unwrap();

    let scan = scan_directory(&ScanOptions::new(root)).unwrap();
    let plan = build_plan(
        &scan.files,
        &scan.siblings_by_dir,
        &RenameMode::CleanDots {
            normalize_spaces: true,
        },
        &PlannerSettings {
            collision_handling: CollisionHandling::Skip,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(plan.pending_count, 1);
    assert_eq!(plan.skipped_noop_count, 1);
    assert_eq!(plan.skipped_collision_count, 1);

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let outcome = execute_plan(&plan, data_dir.path(), &cancel_flag, |ev| events.push(ev)).unwrap();

    assert_eq!(outcome.summary.renamed_count, 1);
    assert_eq!(outcome.summary.skipped_count, 2);
    assert_eq!(outcome.summary.failed_count, 0);
    assert!(!outcome.summary.cancelled);
    assert!(outcome.summary.undo_available);

    let names = list_exact_names(root);
    assert!(names.contains("alpha beta.txt"));
    assert!(names.contains("alpha_beta.txt"));
    assert!(names.contains("already clean.txt"));
    assert_eq!(
        fs::read(root.join("alpha beta.txt")).unwrap(),
        b"alpha-data"
    );
    assert_eq!(
        fs::read(root.join("alpha_beta.txt")).unwrap(),
        b"collision-data"
    );

    assert_no_temp_files_on_disk(root);
    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);
    assert!(
        !journal_file_path(data_dir.path()).exists(),
        "recovery_journal.json should be deleted after clean completion"
    );

    let tags: Vec<LogTag> = events
        .iter()
        .filter_map(|ev| match ev {
            ExecutionEvent::Log(l) => Some(l.tag),
            ExecutionEvent::Progress(_) => None,
        })
        .collect();
    assert!(tags.contains(&LogTag::Renamed));
    assert_eq!(tags.iter().filter(|&&t| t == LogTag::Skipped).count(), 2);
    assert_eq!(tags.last(), Some(&LogTag::Completed));
}

#[test]
fn zero_pending_items_emits_logs_and_does_not_write_journal() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("already clean.txt"), b"ok").unwrap();
    fs::write(root.join("---.txt"), b"dashes").unwrap();

    let scan = scan_directory(&ScanOptions::new(root)).unwrap();
    let plan = build_plan(
        &scan.files,
        &scan.siblings_by_dir,
        &RenameMode::CleanDots {
            normalize_spaces: true,
        },
        &PlannerSettings::default(),
    )
    .unwrap();

    assert_eq!(plan.pending_count, 0);
    assert_eq!(plan.skipped_noop_count, 1);
    assert_eq!(plan.invalid_count, 1);

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let outcome = execute_plan(&plan, data_dir.path(), &cancel_flag, |ev| events.push(ev)).unwrap();

    assert_eq!(outcome.summary.renamed_count, 0);
    assert_eq!(outcome.summary.skipped_count, 1);
    assert_eq!(outcome.summary.failed_count, 1);
    assert!(!outcome.summary.cancelled);
    assert!(!outcome.summary.undo_available);
    assert!(
        !journal_file_path(data_dir.path()).exists(),
        "recovery_journal.json must not be created when there are 0 pending items"
    );

    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);

    let tags: Vec<LogTag> = events
        .iter()
        .filter_map(|ev| match ev {
            ExecutionEvent::Log(l) => Some(l.tag),
            ExecutionEvent::Progress(_) => None,
        })
        .collect();
    assert!(tags.contains(&LogTag::Skipped));
    assert!(tags.contains(&LogTag::Failed));
    assert_eq!(tags.last(), Some(&LogTag::Completed));
}

#[test]
fn windows_case_only_rename_changes_exact_casing_on_disk() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("photo.jpg"), b"jpeg-payload").unwrap();

    let scan = scan_directory(&ScanOptions::new(root)).unwrap();
    let plan = build_plan(
        &scan.files,
        &scan.siblings_by_dir,
        &RenameMode::CaseConvert {
            style: CaseStyle::UpperCase,
        },
        &PlannerSettings::default(),
    )
    .unwrap();

    assert_eq!(plan.pending_count, 1);
    assert_eq!(plan.items[0].target_name, "PHOTO.jpg");

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let outcome = execute_plan(&plan, data_dir.path(), &cancel_flag, |ev| events.push(ev)).unwrap();

    assert_eq!(outcome.summary.renamed_count, 1);
    assert_eq!(outcome.summary.failed_count, 0);

    // Inspect exact on-disk casing via read_dir (not case-insensitive Path::exists).
    let names = list_exact_names(root);
    assert!(
        names.contains("PHOTO.jpg"),
        "expected exact 'PHOTO.jpg' on disk, found: {names:?}"
    );
    assert!(
        !names.contains("photo.jpg"),
        "lowercase 'photo.jpg' should no longer exist, found: {names:?}"
    );
    assert_eq!(fs::read(root.join("PHOTO.jpg")).unwrap(), b"jpeg-payload");

    assert_no_temp_files_on_disk(root);
    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);
    assert!(!journal_file_path(data_dir.path()).exists());
}

#[test]
fn windows_swap_and_three_file_cycle_preserve_all_contents() {
    let data_dir = TempDir::new().unwrap();
    let cancel_flag = Arc::new(AtomicBool::new(false));

    // Subtest A: 2-file swap (a.txt <-> b.txt)
    let swap_dir = TempDir::new().unwrap();
    let sroot = swap_dir.path();
    fs::write(sroot.join("a.txt"), b"CONTENT_A").unwrap();
    fs::write(sroot.join("b.txt"), b"CONTENT_B").unwrap();

    let swap_plan = make_pending_plan(vec![
        make_pending_item(sroot, "a.txt", "b.txt"),
        make_pending_item(sroot, "b.txt", "a.txt"),
    ]);

    let mut swap_events = Vec::new();
    let swap_out = execute_plan(&swap_plan, data_dir.path(), &cancel_flag, |ev| {
        swap_events.push(ev)
    })
    .unwrap();
    assert_eq!(swap_out.summary.renamed_count, 2);
    assert_eq!(swap_out.summary.failed_count, 0);
    assert_eq!(fs::read(sroot.join("a.txt")).unwrap(), b"CONTENT_B");
    assert_eq!(fs::read(sroot.join("b.txt")).unwrap(), b"CONTENT_A");
    assert_no_temp_files_on_disk(sroot);
    assert_no_temp_name_leaked(&swap_events);
    assert_monotonic_progress(&swap_events);
    assert!(!journal_file_path(data_dir.path()).exists());

    // Subtest B: 3-file cycle (a -> b -> c -> a)
    let cycle_dir = TempDir::new().unwrap();
    let croot = cycle_dir.path();
    fs::write(croot.join("a.txt"), b"ONE").unwrap();
    fs::write(croot.join("b.txt"), b"TWO").unwrap();
    fs::write(croot.join("c.txt"), b"THREE").unwrap();

    let cycle_plan = make_pending_plan(vec![
        make_pending_item(croot, "a.txt", "b.txt"),
        make_pending_item(croot, "b.txt", "c.txt"),
        make_pending_item(croot, "c.txt", "a.txt"),
    ]);

    let mut cycle_events = Vec::new();
    let cycle_out = execute_plan(&cycle_plan, data_dir.path(), &cancel_flag, |ev| {
        cycle_events.push(ev)
    })
    .unwrap();
    assert_eq!(cycle_out.summary.renamed_count, 3);
    assert_eq!(cycle_out.summary.failed_count, 0);
    assert_eq!(fs::read(croot.join("b.txt")).unwrap(), b"ONE");
    assert_eq!(fs::read(croot.join("c.txt")).unwrap(), b"TWO");
    assert_eq!(fs::read(croot.join("a.txt")).unwrap(), b"THREE");
    assert_no_temp_files_on_disk(croot);
    assert_no_temp_name_leaked(&cycle_events);
    assert_monotonic_progress(&cycle_events);
    assert!(!journal_file_path(data_dir.path()).exists());
}

#[test]
fn pass1_failure_leaves_failed_file_and_continues_remaining() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("a.txt"), b"A").unwrap();
    fs::write(root.join("locked.txt"), b"LOCKED").unwrap();
    fs::write(root.join("c.txt"), b"C").unwrap();

    let plan = make_pending_plan(vec![
        make_pending_item(root, "a.txt", "a_renamed.txt"),
        make_pending_item(root, "locked.txt", "locked_renamed.txt"),
        make_pending_item(root, "c.txt", "c_renamed.txt"),
    ]);

    // On Windows, hold an exclusive non-shared file handle on `locked.txt` to trigger a real
    // OS sharing violation during Pass 1.
    #[cfg(windows)]
    let _exclusive_handle = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(root.join("locked.txt"))
            .expect("should acquire exclusive lock on locked.txt")
    };

    #[cfg(not(windows))]
    fs::remove_file(root.join("locked.txt")).unwrap();

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let outcome = execute_plan(&plan, data_dir.path(), &cancel_flag, |ev| events.push(ev)).unwrap();

    #[cfg(windows)]
    drop(_exclusive_handle);

    assert_eq!(outcome.summary.renamed_count, 2);
    assert_eq!(outcome.summary.failed_count, 1);
    assert_eq!(outcome.summary.rolled_back_count, 0);
    assert!(!outcome.summary.cancelled);

    assert_eq!(fs::read(root.join("a_renamed.txt")).unwrap(), b"A");
    assert_eq!(fs::read(root.join("c_renamed.txt")).unwrap(), b"C");
    #[cfg(windows)]
    {
        assert!(root.join("locked.txt").exists());
        assert_eq!(fs::read(root.join("locked.txt")).unwrap(), b"LOCKED");
    }
    assert!(!root.join("locked_renamed.txt").exists());

    assert_no_temp_files_on_disk(root);
    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);
    assert!(!journal_file_path(data_dir.path()).exists());

    let failed_logs: Vec<_> = events
        .iter()
        .filter_map(|ev| match ev {
            ExecutionEvent::Log(l) if l.tag == LogTag::Failed => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(failed_logs.len(), 1);
}

struct Pass2IntruderHook {
    target_to_block: PathBuf,
}

impl ExecutionHooks for Pass2IntruderHook {
    fn on_before_pass2_item(&mut self, _index: usize, _original_path: &Path, target_path: &Path) {
        if target_path == self.target_to_block {
            // Simulate an external program creating the target file between planning and Pass 2.
            fs::write(target_path, b"INTRUDER_DO_NOT_OVERWRITE").unwrap();
        }
    }
}

#[test]
fn pass2_failure_rolls_back_single_file_without_clobbering_and_continues() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("a.txt"), b"A_ORIG").unwrap();
    fs::write(root.join("b.txt"), b"B_ORIG").unwrap();
    fs::write(root.join("c.txt"), b"C_ORIG").unwrap();

    let plan = make_pending_plan(vec![
        make_pending_item(root, "a.txt", "a_new.txt"),
        make_pending_item(root, "b.txt", "b_new.txt"),
        make_pending_item(root, "c.txt", "c_new.txt"),
    ]);

    let hook = Pass2IntruderHook {
        target_to_block: root.join("b_new.txt"),
    };

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let outcome = execute_plan_with_hooks(
        &plan,
        data_dir.path(),
        &cancel_flag,
        |ev| events.push(ev),
        hook,
    )
    .unwrap();

    assert_eq!(outcome.summary.renamed_count, 2);
    assert_eq!(outcome.summary.failed_count, 1);
    assert_eq!(outcome.summary.rolled_back_count, 1);
    assert_eq!(outcome.summary.unresolved_count, 0);
    assert!(!outcome.summary.cancelled);

    // Intruder file at b_new.txt MUST NOT be overwritten, and b.txt MUST be restored.
    assert_eq!(
        fs::read(root.join("b_new.txt")).unwrap(),
        b"INTRUDER_DO_NOT_OVERWRITE"
    );
    assert_eq!(fs::read(root.join("b.txt")).unwrap(), b"B_ORIG");
    assert_eq!(fs::read(root.join("a_new.txt")).unwrap(), b"A_ORIG");
    assert_eq!(fs::read(root.join("c_new.txt")).unwrap(), b"C_ORIG");

    assert_no_temp_files_on_disk(root);
    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);
    assert!(!journal_file_path(data_dir.path()).exists());
}

struct CancelAtPass1IndexHook {
    trigger_index: usize,
    cancel_flag: Arc<AtomicBool>,
    block_original_on_trigger: Option<PathBuf>,
}

impl ExecutionHooks for CancelAtPass1IndexHook {
    fn on_before_pass1_item(&mut self, index: usize, _original_path: &Path) {
        if index == self.trigger_index {
            if let Some(block_path) = &self.block_original_on_trigger {
                fs::write(block_path, b"BLOCKING_FILE").unwrap();
            }
            self.cancel_flag.store(true, Ordering::SeqCst);
        }
    }
}

#[test]
fn cancel_mid_pass1_rolls_back_temp_files_and_cleans_journal() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    for i in 1..=4 {
        fs::write(root.join(format!("f{i}.txt")), format!("DATA_{i}")).unwrap();
    }

    let plan = make_pending_plan(vec![
        make_pending_item(root, "f1.txt", "g1.txt"),
        make_pending_item(root, "f2.txt", "g2.txt"),
        make_pending_item(root, "f3.txt", "g3.txt"),
        make_pending_item(root, "f4.txt", "g4.txt"),
    ]);

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let hook = CancelAtPass1IndexHook {
        trigger_index: 2, // f1.txt and f2.txt are already at tmp_<uuid> when cancel triggers.
        cancel_flag: Arc::clone(&cancel_flag),
        block_original_on_trigger: None,
    };

    let mut events = Vec::new();
    let outcome = execute_plan_with_hooks(
        &plan,
        data_dir.path(),
        &cancel_flag,
        |ev| events.push(ev),
        hook,
    )
    .unwrap();

    assert!(outcome.summary.cancelled);
    assert_eq!(outcome.summary.renamed_count, 0);
    assert_eq!(outcome.summary.rolled_back_count, 2);
    assert_eq!(outcome.summary.unresolved_count, 0);
    assert!(!outcome.summary.undo_available);

    for i in 1..=4 {
        assert_eq!(
            fs::read_to_string(root.join(format!("f{i}.txt"))).unwrap(),
            format!("DATA_{i}")
        );
        assert!(!root.join(format!("g{i}.txt")).exists());
    }

    assert_no_temp_files_on_disk(root);
    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);
    assert!(!journal_file_path(data_dir.path()).exists());

    let saw_cancelled_phase = events.iter().any(|ev| {
        matches!(
            ev,
            ExecutionEvent::Progress(p) if p.phase == ExecutionPhase::Cancelled && p.percentage == 100
        )
    });
    assert!(saw_cancelled_phase);
}

#[test]
fn cancel_rollback_failure_retains_only_unresolved_entries_in_journal() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("f1.txt"), b"ORIG_1").unwrap();
    fs::write(root.join("f2.txt"), b"ORIG_2").unwrap();

    let plan = make_pending_plan(vec![
        make_pending_item(root, "f1.txt", "g1.txt"),
        make_pending_item(root, "f2.txt", "g2.txt"),
    ]);

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let hook = CancelAtPass1IndexHook {
        trigger_index: 1, // f1.txt is now at tmp_<uuid>; create a blocker at f1.txt and cancel.
        cancel_flag: Arc::clone(&cancel_flag),
        block_original_on_trigger: Some(root.join("f1.txt")),
    };

    let mut events = Vec::new();
    let outcome = execute_plan_with_hooks(
        &plan,
        data_dir.path(),
        &cancel_flag,
        |ev| events.push(ev),
        hook,
    )
    .unwrap();

    assert!(outcome.summary.cancelled);
    assert_eq!(outcome.summary.unresolved_count, 1);
    assert_eq!(fs::read(root.join("f1.txt")).unwrap(), b"BLOCKING_FILE");
    assert_eq!(fs::read(root.join("f2.txt")).unwrap(), b"ORIG_2");
    assert_no_temp_name_leaked(&events);
    assert_monotonic_progress(&events);

    // Journal must remain with ONLY the 1 unresolved entry for f1.txt.
    let status = check_recovery_journal(data_dir.path()).unwrap();
    assert!(status.has_pending_recovery);
    assert_eq!(status.total_entries, 1);
    assert_eq!(status.remaining_temp_files.len(), 1);
    assert_eq!(
        status.remaining_temp_files[0].original_path,
        root.join("f1.txt")
    );
}

#[test]
fn crash_recovery_detects_and_restores_without_clobbering() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    // Entry 1: stranded temp file ready to recover.
    let orig1 = root.join("orig1.txt");
    let temp1 = root.join("tmp_11111111-1111-4111-8111-111111111111");
    let target1 = root.join("target1.txt");
    fs::write(&temp1, b"RECOVERABLE_1").unwrap();

    // Entry 2: stranded temp file, but original_path is unexpectedly occupied.
    let orig2 = root.join("orig2.txt");
    let temp2 = root.join("tmp_22222222-2222-4222-8222-222222222222");
    let target2 = root.join("target2.txt");
    fs::write(&temp2, b"RECOVERABLE_2").unwrap();
    fs::write(&orig2, b"DO_NOT_CLOBBER").unwrap();

    // Entry 3: already finished Pass 2 (no temp file left on disk).
    let orig3 = root.join("orig3.txt");
    let temp3 = root.join("tmp_33333333-3333-4333-8333-333333333333");
    let target3 = root.join("target3.txt");
    fs::write(&target3, b"ALREADY_DONE_3").unwrap();

    let journal = RecoveryJournal::new(
        "batch-crash-test".to_string(),
        BatchKind::Rename,
        vec![
            RecoveryEntry {
                original_path: orig1.clone(),
                temp_path: temp1.clone(),
                target_path: target1,
            },
            RecoveryEntry {
                original_path: orig2.clone(),
                temp_path: temp2.clone(),
                target_path: target2,
            },
            RecoveryEntry {
                original_path: orig3,
                temp_path: temp3,
                target_path: target3,
            },
        ],
    );
    write_journal(data_dir.path(), &journal).unwrap();

    // Startup inspection detects 2 remaining temp files.
    let status = check_recovery_journal(data_dir.path()).unwrap();
    assert!(status.has_pending_recovery);
    assert!(!status.journal_corrupted);
    assert_eq!(status.remaining_temp_files.len(), 2);

    // First recovery pass: restores Entry 1, skips Entry 3, refuses to clobber Entry 2.
    let report1 = recover_interrupted_batch(data_dir.path()).unwrap();
    assert_eq!(report1.restored_count, 1);
    assert_eq!(report1.already_resolved_count, 1);
    assert_eq!(report1.failed_items.len(), 1);
    assert!(!report1.journal_cleaned);

    assert_eq!(fs::read(&orig1).unwrap(), b"RECOVERABLE_1");
    assert!(!temp1.exists());
    assert_eq!(fs::read(&orig2).unwrap(), b"DO_NOT_CLOBBER");
    assert!(temp2.exists());

    // Journal should now contain ONLY Entry 2.
    let status2 = check_recovery_journal(data_dir.path()).unwrap();
    assert!(status2.has_pending_recovery);
    assert_eq!(status2.total_entries, 1);
    assert_eq!(status2.remaining_temp_files.len(), 1);

    // Unblock orig2 and recover again -> Entry 2 restored and journal deleted.
    fs::remove_file(&orig2).unwrap();
    let report2 = recover_interrupted_batch(data_dir.path()).unwrap();
    assert_eq!(report2.restored_count, 1);
    assert!(report2.failed_items.is_empty());
    assert!(report2.journal_cleaned);
    assert_eq!(fs::read(&orig2).unwrap(), b"RECOVERABLE_2");
    assert_no_temp_files_on_disk(root);
    assert!(!journal_file_path(data_dir.path()).exists());

    // Corrupted journal is detected safely and dismissible.
    fs::write(journal_file_path(data_dir.path()), b"corrupt{{{").unwrap();
    let corrupt_status = check_recovery_journal(data_dir.path()).unwrap();
    assert!(corrupt_status.journal_corrupted);
    assert!(!corrupt_status.has_pending_recovery);
    dismiss_recovery_journal(data_dir.path()).unwrap();
    assert!(!journal_file_path(data_dir.path()).exists());
}

#[test]
fn undo_reverses_swap_and_case_only_via_two_pass_with_undo_tag() {
    let work_dir = TempDir::new().unwrap();
    let data_dir = TempDir::new().unwrap();
    let root = work_dir.path();

    fs::write(root.join("a.txt"), b"ORIG_A").unwrap();
    fs::write(root.join("b.txt"), b"ORIG_B").unwrap();
    fs::write(root.join("photo.jpg"), b"ORIG_JPG").unwrap();

    // Forward batch: swap a.txt <-> b.txt AND case-only photo.jpg -> PHOTO.jpg.
    let plan = make_pending_plan(vec![
        make_pending_item(root, "a.txt", "b.txt"),
        make_pending_item(root, "b.txt", "a.txt"),
        make_pending_item(root, "photo.jpg", "PHOTO.jpg"),
    ]);

    let undo_store = UndoStore::new();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut forward_events = Vec::new();
    let forward = execute_plan(&plan, data_dir.path(), &cancel_flag, |ev| {
        forward_events.push(ev)
    })
    .unwrap();
    assert_eq!(forward.summary.renamed_count, 3);
    assert_no_temp_name_leaked(&forward_events);

    undo_store.record_batch(forward.summary.batch_id.clone(), forward.succeeded_pairs);
    let avail = undo_store.availability();
    assert!(avail.available);
    assert_eq!(avail.file_count, 3);

    // First, test Undo cancelled in Pass 1: zero files restored -> Undo batch must be retained.
    let batch = undo_store.peek_batch().unwrap();
    let cancel_hook = CancelAtPass1IndexHook {
        trigger_index: 1,
        cancel_flag: Arc::clone(&cancel_flag),
        block_original_on_trigger: None,
    };
    let mut cancelled_undo_events = Vec::new();
    let cancelled_undo = execute_undo_with_hooks(
        &batch,
        data_dir.path(),
        &cancel_flag,
        |ev| cancelled_undo_events.push(ev),
        cancel_hook,
    )
    .unwrap();
    assert!(cancelled_undo.summary.cancelled);
    assert!(cancelled_undo.succeeded_pairs.is_empty());
    assert_no_temp_name_leaked(&cancelled_undo_events);
    assert_monotonic_progress(&cancelled_undo_events);
    // Simulate IPC undo retention rule: only clear when !succeeded_pairs.is_empty().
    if !cancelled_undo.succeeded_pairs.is_empty() {
        undo_store.clear();
    }
    assert!(undo_store.availability().available);

    // Now run full Undo with reset cancel_flag.
    cancel_flag.store(false, Ordering::SeqCst);
    let batch = undo_store.peek_batch().unwrap();
    let mut undo_events = Vec::new();
    let undone = execute_undo(&batch, data_dir.path(), &cancel_flag, |ev| {
        undo_events.push(ev)
    })
    .unwrap();
    assert_eq!(undone.summary.renamed_count, 3);
    assert_eq!(undone.summary.failed_count, 0);
    assert!(!undone.summary.cancelled);
    if !undone.succeeded_pairs.is_empty() {
        undo_store.clear();
    }
    assert!(!undo_store.availability().available);

    // Verify exact restored filenames (including lowercase "photo.jpg") and original contents.
    let names = list_exact_names(root);
    assert!(names.contains("a.txt"));
    assert!(names.contains("b.txt"));
    assert!(
        names.contains("photo.jpg"),
        "expected exact lowercase 'photo.jpg' after undo, got: {names:?}"
    );
    assert!(!names.contains("PHOTO.jpg"));
    assert_eq!(fs::read(root.join("a.txt")).unwrap(), b"ORIG_A");
    assert_eq!(fs::read(root.join("b.txt")).unwrap(), b"ORIG_B");
    assert_eq!(fs::read(root.join("photo.jpg")).unwrap(), b"ORIG_JPG");

    let undo_tags: Vec<LogTag> = undo_events
        .iter()
        .filter_map(|ev| match ev {
            ExecutionEvent::Log(l) => Some(l.tag),
            ExecutionEvent::Progress(_) => None,
        })
        .collect();
    assert_eq!(undo_tags.iter().filter(|&&t| t == LogTag::Undo).count(), 3);
    assert_eq!(undo_tags.last(), Some(&LogTag::Completed));

    assert_no_temp_files_on_disk(root);
    assert_no_temp_name_leaked(&undo_events);
    assert_monotonic_progress(&undo_events);
    assert!(!journal_file_path(data_dir.path()).exists());
}

#[test]
fn settings_atomic_save_reload_partial_and_corrupt_fallback() {
    let data_dir = TempDir::new().unwrap();
    let nested_dir = data_dir.path().join("RenamifyNested");

    // Missing directory & file -> defaults.
    let defaults = load_settings(&nested_dir);
    assert_eq!(defaults, AppSettings::default());
    assert_eq!(defaults.theme, ThemePreference::System);
    assert_eq!(defaults.accent_color, AccentColor::Blue);
    assert_eq!(defaults.numeric_scope, NumericScope::PerFolder);
    assert_eq!(defaults.collision_handling, CollisionHandling::Skip);
    assert_eq!(defaults.random_suffix_case, RandomSuffixCase::Lowercase);
    assert!(!defaults.include_hidden_files);

    // Atomic save creates missing directory and persists camelCase JSON cleanly.
    let custom = AppSettings {
        theme: ThemePreference::Dark,
        accent_color: AccentColor::Purple,
        numeric_scope: NumericScope::Global,
        collision_handling: CollisionHandling::AutoSuffix,
        random_suffix_case: RandomSuffixCase::Mixed,
        include_hidden_files: true,
    };
    save_settings(&nested_dir, &custom).unwrap();

    let raw_json = fs::read_to_string(settings_file_path(&nested_dir)).unwrap();
    assert!(raw_json.contains("\"accentColor\": \"purple\""));
    assert!(raw_json.contains("\"numericScope\": \"global\""));
    assert!(raw_json.contains("\"collisionHandling\": \"autoSuffix\""));
    assert!(raw_json.contains("\"randomSuffixCase\": \"mixed\""));
    assert!(raw_json.contains("\"includeHiddenFiles\": true"));

    // Verify no leftover atomic `.tmp` files remain in nested_dir.
    let files = list_exact_names(&nested_dir);
    assert_eq!(files.len(), 1);
    assert!(files.contains("settings.json"));

    assert_eq!(load_settings(&nested_dir), custom);

    // Partial JSON merges cleanly with defaults for omitted fields.
    fs::write(settings_file_path(&nested_dir), r#"{"theme": "light"}"#).unwrap();
    let partial = load_settings(&nested_dir);
    assert_eq!(partial.theme, ThemePreference::Light);
    assert_eq!(partial.accent_color, AccentColor::Blue);
    assert_eq!(partial.collision_handling, CollisionHandling::Skip);

    // Corrupted JSON falls back cleanly to defaults without panicking.
    fs::write(settings_file_path(&nested_dir), "{ invalid json !!!").unwrap();
    assert_eq!(load_settings(&nested_dir), AppSettings::default());
}

#[test]
fn app_state_busy_lock_and_cancel_hygiene() {
    let data_dir = TempDir::new().unwrap();
    let state = AppState::with_data_dir(data_dir.path().to_path_buf());

    // Cancel while idle returns false and must NOT set cancel_flag.
    assert!(!state.request_cancel());
    assert!(!state.cancel_flag.load(Ordering::SeqCst));

    // Acquiring BusyGuard blocks concurrent operations with OperationInProgress.
    let guard = state.try_acquire_busy().unwrap();
    let second = state.try_acquire_busy().unwrap_err();
    assert!(matches!(second, CoreError::OperationInProgress));

    // Cancel while busy returns true and sets cancel_flag.
    assert!(state.request_cancel());
    assert!(state.cancel_flag.load(Ordering::SeqCst));

    // Dropping BusyGuard releases lock AND clears cancel_flag so it cannot leak.
    drop(guard);
    assert!(!state.is_busy.load(Ordering::SeqCst));
    assert!(!state.cancel_flag.load(Ordering::SeqCst));

    // Subsequent operation starts cleanly with cancel_flag = false.
    let guard2 = state.try_acquire_busy().unwrap();
    assert!(!state.cancel_flag.load(Ordering::SeqCst));
    drop(guard2);
}

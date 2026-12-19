# Renamify Progress Log

## Project Status
- **Product:** Renamify (`v0.1.0`, `com.renamify.app`)
- **Overall Phase:** Phase 5 — Milestone 3 of 5 (Rust Safe Executor, Crash Recovery, Undo, Settings, IPC Layer & Integration Tests)
- **Status:** Milestone 1 **Verified** (including manual `npm run tauri dev` visual check); Milestone 2 **Verified** (21/21 unit tests); Milestone 3 **Verified** (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` with zero warnings, and `cargo test` — 35/35 passing: 23 unit tests + 12 real Windows integration tests).

## Current Milestone
- **Milestone 3:** Rust Safe Executor, Crash Recovery, Undo, Settings, IPC Layer & Integration Tests — **Verified**

## Completed
- **Milestone 1 — Verified:**
  - Local `git init -b main` (no commits, remotes, or pushes created).
  - Frontend scaffold (`React 19`, `TypeScript strict`, `Vite`, `Tailwind CSS v4`, locally bundled `Inter Variable` & `JetBrains Mono Variable` via Fontsource), custom titlebar shell, default Tauri icons (temp PNG deleted; `src-tauri/icons/app-icon.png` untouched).
  - Foundational docs (`.gitignore`, `LICENSE`, `AGENTS.md`, `ARCHITECTURE.md`, `README.md`, `PROGRESS.md`) and `.github/workflows/ci.yml`.
  - All Milestone 1 local checks verified: `npm ci`, `npx tsc --noEmit`, `npm run lint`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and manual `npm run tauri dev` visual check.
- **Milestone 2 — Verified:**
  - `src-tauri/src/core/error.rs`, `models.rs`, `path_utils.rs`, `scanner.rs`, `planner.rs`: `thiserror` error types, `#[serde(rename_all = "camelCase")]` domain models, pure lexical `\\?\` extended-length path normalization & Windows filename/prefix validation, deterministic Windows-safe directory scanning (`siblings_by_dir`, `FILE_ATTRIBUTE_SYSTEM`/`FILE_ATTRIBUTE_HIDDEN`/symlink handling, 6 categories), and deterministic Modes 1–3 planning with per-folder case-insensitive collision resolution (`Skip` & `AutoSuffix`).
  - Verified with 21/21 passing unit tests.
- **Milestone 3 — Verified:**
  - `src-tauri/src/core/error.rs`: Added Milestone 3 variants (`OperationInProgress`, `NothingToUndo`, `DataDirUnavailable`, `Serialization`, `TaskJoin`) and structured `ErrorPayload` `Serialize` impl for non-panicking Tauri IPC errors.
  - `src-tauri/src/core/models.rs`: Aligned `CollisionHandling` `#[default]` to `Skip` so `PlannerSettings::default()` and `AppSettings::default()` stay consistent.
  - `src-tauri/src/core/path_utils.rs`: Added `path_exists_verbatim`, `atomic_write_json` (temp sibling write + flush + `sync_all` + atomic replace with transient lock retry), and `rename_no_replace` (`symlink_metadata` pre-check + `kernel32::MoveFileExW(src, dst, 0)` omitting `MOVEFILE_REPLACE_EXISTING`, mapping both `ERROR_ALREADY_EXISTS` (183) and `ERROR_FILE_EXISTS` (80) to `ErrorKind::AlreadyExists`).
  - `src-tauri/src/core/settings.rs`: Implemented `AppSettings` (`#[serde(default, rename_all = "camelCase")]`) with exact 6 locked settings (`theme`, `accentColor` with macOS Blue default + 5 presets, `numericScope`, `collisionHandling`, `randomSuffixCase`, `includeHiddenFiles`), `%APPDATA%\Renamify\settings.json` resolution with injectable `data_dir`, atomic saves, and safe fallback on missing/partial/corrupted JSON.
  - `src-tauri/src/core/recovery.rs`: Implemented `RecoveryJournal` (`chrono` UTC RFC 3339 timestamps, `BatchKind`, `RecoveryEntry`), single pre-Pass 1 atomic journal write, clean deletion or unresolved-only trimming (`update_or_delete_journal`), startup inspection (`check_recovery_journal` with corrupt-JSON handling and stale-journal auto-cleanup), non-clobbering restoration (`recover_interrupted_batch`), and `dismiss_recovery_journal`.
  - `src-tauri/src/core/executor.rs`: Implemented strict two-phase safe execution (`Original -> tmp_<uuid> -> Target`) with zero-pending-items guard, monotonic `processed`/`percentage` progress (`0..=50` Pass 1, `50..=100` Pass 2), strict temp-name secrecy across all `ActivityLogEntry` fields, exact locked log tags (`[RENAMED]`, `[SKIPPED]`, `[FAILED]`, `[COMPLETED]`, `[UNDO]`), best-effort Pass 1 & Pass 2 handling with immediate per-file Pass 2 rollback, cooperative `Arc<AtomicBool>` cancellation with temp rollback, and injectable `ExecutionHooks` for deterministic fault testing.
  - `src-tauri/src/core/undo.rs`: Implemented thread-safe single-level `UndoStore` and `execute_undo` reusing the exact two-phase safe executor pipeline with `[UNDO]` log tags, cancellation rollback, and crash recovery protection.
  - `src-tauri/src/commands.rs` & `src-tauri/src/lib.rs`: Registered managed `AppState` (`BusyGuard` RAII lock guarding `start_rename`, `undo_last_batch`, `check_recovery_journal`, `recover_interrupted_batch`, and `dismiss_recovery_journal`; race-safe `cancel_operation` flag hygiene; Undo retention when zero files restored) and wired all 11 typed Tauri v2 IPC commands with `spawn_blocking` and `tauri::ipc::Channel<ExecutionEvent>` streaming.
  - `src-tauri/tests/milestone3_integration.rs`: Added 12 real Windows `tempfile::TempDir` integration tests covering standard 2-pass batch, zero-pending guard, exact Windows case-only rename (`photo.jpg -> PHOTO.jpg`), 2-file swap & 3-file cycle, real Windows exclusive-lock Pass 1 failure (`share_mode(0)`), Pass 2 intruder rollback without clobbering, mid-Pass 1 cancellation rollback, cancel rollback failure journal retention, end-to-end crash recovery without clobbering, Undo swap + case-only + cancelled-undo retention, settings atomic save/reload/corrupt fallback, and `AppState` busy-lock/cancel hygiene.
  - Local verification via dynamic `vswhere.exe -all -prerelease -products * -latest -property installationPath` + `vcvars64.bat`:
    - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`: exit code `0`.
    - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: exit code `0` (`11.53s`; zero warnings — prior `chrono` unused-dependency warning eliminated).
    - `cargo test --manifest-path src-tauri/Cargo.toml`: exit code `0` (`44.06s`; `23 passed` unit tests in `renamify_lib` + `12 passed` integration tests in `milestone3_integration`, `0 failed`, `0 ignored`).
    - Confirmed `src/` and `src-tauri/Cargo.toml` remain unmodified and `%APPDATA%\Renamify\` was untouched (`Test-Path "$env:APPDATA\Renamify"` = `False`).
- **Implemented but unverified:**
  - `.github/workflows/ci.yml` execution on GitHub Actions `windows-latest` (not yet pushed).

## In Progress
- None.

## Pending
- Milestone 4: Full two-column workspace UI, virtual preview/log lists, `requestAnimationFrame` Channel event batching, Crash Recovery modal, and Settings modal.
- Milestone 5: Release workflow, NSIS/Portable packaging, and `THIRD_PARTY_NOTICES.md`.

## Known Issues
- None. (The prior Milestone 2 `cargo::unused_dependencies` warning for `chrono` was eliminated in Milestone 3.)

### Error Log (5-Field Format)
- **Problem:** Initial `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` in Milestone 1 exited with code `1` (`error: linker 'link.exe' not found`).
- **Root Cause:** Visual Studio Build Tools is installed as a prerelease instance (`Visual Studio 18 BuildTools`), so `vswhere.exe` without `-prerelease` returned `[]`, and `link.exe` is not on the default `PATH`.
- **Attempted Solutions:** Initially searched default `PATH` and ran `vswhere -all -products *` without `-prerelease`, which missed the prerelease Build Tools installation.
- **Resolution:** Resolved! Located the Build Tools installation dynamically via `vswhere.exe -all -prerelease -products * -latest -property installationPath` and initialized `VC\Auxiliary\Build\vcvars64.bat` in the same shell session before running Cargo.
- **Prevention / Notes:** Documented in `AGENTS.md` under Section 7 (`Windows MSVC Toolchain Resolution`). Always resolve MSVC dynamically with `-prerelease` and never hardcode machine-specific drive or installation paths in repository files.

## Lessons Learned
- `split_stem_and_extension` must return `(filename, "")` immediately when a compound extension matches at index `0` (e.g., a literal dotfile named `.tar.gz`), rather than falling through to `rfind('.')`.
- Using `fs::read_dir` on every visited directory for `siblings_by_dir` guarantees collision detection accounts for hidden files, system files, symlinks, and subdirectories without depending on post-filter walker output.
- Computing Mode 1 `Alphanumeric`/`Alphabetical` capacity from the case-insensitive alphabet size (`36^len` / `26^len`) and switching to a shuffled canonical pool at >=50% occupancy guarantees `O(capacity)` termination even at 100% folder capacity.
- On Windows, Rust's `std::fs::rename` calls `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`, which can silently clobber unexpected files during Pass 2 or Crash Recovery; invoking `kernel32::MoveFileExW(src, dst, 0)` alongside a `symlink_metadata` pre-check prevents accidental overwrites atomically at the OS level with zero extra crates.
- Guarding `check_recovery_journal` with the same `BusyGuard` as `start_rename` and `undo_last_batch` ensures startup/manual recovery inspection can never race with or delete an active batch's `recovery_journal.json`.

## Important Decisions
- Dotfiles on Windows (`include_hidden = false`) follow Windows Explorer behavior (`FILE_ATTRIBUTE_HIDDEN` only).
- All IPC-ready domain models and IPC error payloads use `#[serde(rename_all = "camelCase")]`.
- `CollisionHandling` defaults to `Skip` across both `PlannerSettings` and `AppSettings`; `AutoSuffix` uses `{stem} (1).{ext}` (Windows Explorer convention).
- `AccentColor` presets: `Blue` (macOS Blue default), `Purple`, `Pink`, `Orange`, `Green`, `Graphite`.
- `to_extended_length_path` performs pure lexical normalization (`/` → `\`, redundant separator collapse, `.` / `..` resolution) before prepending `\\?\` or `\\?\UNC\`, without calling `fs::canonicalize`.
- `UndoStore` retains the last batch if an Undo operation restores zero files (e.g., cancelled during Pass 1 with full rollback) and clears once at least one file has been restored in Pass 2.

## Next Steps
- Begin Milestone 4 planning and implementation (frontend two-column workspace UI, Zustand stores, virtual preview & Activity Log lists with `requestAnimationFrame` Channel batching, Recovery prompt, and Settings modal).

## Last Updated
- 2026-12-19

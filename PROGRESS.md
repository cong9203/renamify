# Renamify Progress Log

## Project Status
- **Product:** Renamify (`v0.1.0`, `com.renamify.app`)
- **Overall Phase:** Phase 5 — Milestone 5 of 5 (Hardening, Windows Packaging, Release CI & Public-Readiness Docs) — **Complete & Locally Verified (Awaiting User Release Gate)**
- **Status:** Milestones 1–4 **Verified** (36/36 Rust tests including `#04-I` full binary relink); Milestone 5 **Locally Verified** (`npx tsc --noEmit`, `npm run lint`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 36/36, `npm run tauri build`, and `scripts/package-release.ps1` all passed with exit code `0`).

## Current Milestone
- **Milestone 5:** Hardening, Windows Packaging (NSIS + Portable), Release CI & Public-Readiness Docs — **Locally Verified** (repository remains Private until user commits, pushes, and approves publishing tag `v0.1.0`).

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
- **Milestone 4 — Automated Checks Verified (Interactive Manual QA Pending):**
  - `src/types/ipc.ts` & `src/lib/ipc.ts`: Authored exact 1-to-1 TypeScript wire types matching all Rust `#[serde(rename_all = "camelCase")]` and tagged-enum definitions (`FilterSelection`, `RandomizeStrategy`, `RenameMode`, `PlanStatus`, `ValidationError`, `ExecutionEvent`, `AppSettings`, `RecoveryStatus`, `RecoveryReport`, `UndoAvailability`, `ExecutionSummary`, `ErrorPayload`), wrapped all 11 Tauri IPC commands plus `@tauri-apps/plugin-dialog` directory picker, and implemented `createRafEventBatcher` for `requestAnimationFrame`-batched `Channel<ExecutionEvent>` ingestion with synchronous settlement flush.
  - `src/stores/useAppStore.ts`: Implemented Zustand state store managing startup initialization (`load_settings`, `get_undo_availability`, `check_recovery_journal`), serialized settings auto-save with automatic rollback on failure, race-free `scan_directory` and debounced `preview_plan` sequencing (passing `ScanResult.files`, `ScanResult.siblingsByDir`, and `RenamePlan` verbatim to Rust), strict Execution Lock, and post-execution folder re-scan preserving Activity Log and final progress bar state.
  - `src/styles/index.css`, `src/components/ui/primitives.tsx`, & `src/components/Titlebar.tsx`: Implemented macOS 27 solid-surface Light/Dark theme tokens (`system`, `light`, `dark`) and all 6 curated Accent Color presets (`blue` default + `purple`, `pink`, `orange`, `green`, `graphite`), concentric radii (`16/12/10/8/6px`), `OvalToggle`, `SegmentedControl`, `Card`, modal-only internal `.modal-backdrop` blur, and themed `36px` titlebar with Settings trigger and active-execution window Close (`×`) guard.
  - `src/components/ScanFilterCard.tsx`, `ModeOptionsCard.tsx`, `ActionFooter.tsx`, & `WorkspaceRightPane.tsx`: Implemented the two-column workspace with pinned `ActionFooter` (`Start Processing` / `Cancel` & `Undo Last Batch`) and scrollable left control cards for `960x640` safety, breadcrumb folder bar, `Include Subfolders`, shared 6-category filter chips (`All`/`None`), all 3 rename modes (inline prefix validation, `2..=5` suffix length, `Re-shuffle`, Clean Dots + Normalize Spaces, exact 5 Case Converter styles), `@tanstack/react-virtual` `Preview` & `Activity Log` lists (with truncation + `title` tooltips and locked 5 tags), `Clear Log`, and anchored horizontal linear progress bar (`%`, `processed/total`, phase label).
  - `src/components/SettingsModal.tsx`, `CrashRecoveryDialog.tsx`, & `src/App.tsx`: Implemented macOS System Settings modal (`Appearance`, `Renaming`, `Scanning`, `About`), strictly blocking startup Crash Recovery dialog (no silent backdrop/`Esc` dismissal while unresolved; never exposing raw `tmp_<uuid>` names), OS `prefers-color-scheme` sync, and native Tauri v2 folder Drag & Drop with safe empty/multi-item/non-directory handling and Execution Lock guard.
  - Local automated verification results:
    - `npx tsc --noEmit`: exit code `0` (`9.48s`).
    - `npm run lint`: exit code `0` (`6.40s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`8.84s` Vite bundle).
    - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`: exit code `0`.
    - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: exit code `0` (`10.25s`, zero warnings).
    - `cargo test --manifest-path src-tauri/Cargo.toml`: exit code `0` (`27.58s`; `23 passed` unit tests + `12 passed` integration tests, `0 failed`, `0 ignored`).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-B (UI/UX Polish & Startup White-Flash Fix) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, & `src/App.tsx`: Set `"visible": false` on `"main"` window, granted `core:window:allow-show`, and called `getCurrentWindow().show()` after React mount and `data-theme` / `data-accent` application via double `requestAnimationFrame` (with `350ms` fallback timer so the window always reveals even if startup IPC fails).
  - `src/components/Titlebar.tsx`: Removed `"Settings"` text label for a compact icon-only `GearSix` button (`aria-label="Settings"`, `title` tooltip, Execution Lock disabled state) and bumped titlebar icon/font sizes slightly.
  - `src/components/ActionFooter.tsx`: Refactored into a single horizontal row (`flex items-center gap-2`) with `flex-1` `Start Processing` / `Cancel` button and compact square icon-only `Undo Last Batch` button (`ArrowCounterClockwise`, `aria-label` + `title` tooltip showing file count when available).
  - `src/components/ui/primitives.tsx` & `src/styles/index.css`: Added smooth macOS-style sliding active thumb animation (`.segmented-thumb`, `200ms cubic-bezier(0.22, 1, 0.36, 1)`, `ResizeObserver` tracking, and `prefers-reduced-motion: reduce` support) to `SegmentedControl`.
  - `src/components/ScanFilterCard.tsx`, `ModeOptionsCard.tsx`, `WorkspaceRightPane.tsx`, `SettingsModal.tsx`, `CrashRecoveryDialog.tsx`, & `src/App.tsx`: Bumped Phosphor icon sizes (`15–18px` inline/control/action icons) and typography scale slightly (`13–14px` base UI, `11.5–12.5px` meta/secondary labels, `12.5–13px` monospace rows with `PREVIEW_ROW_HEIGHT = 52` / `LOG_ROW_HEIGHT = 36` and left column `348px` / `lg:384px`).
  - Local automated verification results (Brief #04-B):
    - `npx tsc --noEmit`: exit code `0` (`6.90s`).
    - `npm run lint`: exit code `0` (`3.59s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`5.88s` Vite bundle).
    - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`: exit code `0`.
    - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: exit code `0` (`8.70s`, zero warnings).
    - `cargo test --manifest-path src-tauri/Cargo.toml`: exit code `0` (`24.77s`; `23 passed` unit tests + `12 passed` integration tests, `0 failed`, `0 ignored`).
    - Confirmed `src-tauri/src/core/`, IPC command signatures, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-C (Full-Height Split-View Header Layout & Larger Settings Modal) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src/lib/window.ts` & `src/components/WindowControls.tsx`: Extracted reusable window controls (`minimize`, `toggleMaximize`, `close`, `onResized` maximized sync, Execution Lock Close guard) plus icon-only Settings button (`GearSix`), and removed standalone `src/components/Titlebar.tsx`.
  - `src/App.tsx`: Removed full-width top titlebar strip; extended both columns to full window height (`h-screen`) with a `h-12` left identity header (dynamic `src/assets/app-icon.*` loading + fallback, `Renamify` title, `v0.1.0` badge, `data-tauri-drag-region`, double-click maximize/restore) above scrollable cards and pinned `ActionFooter`.
  - `src/components/WorkspaceRightPane.tsx`: Unified the right card's `h-12` top header row with `Preview`/`Activity Log` `SegmentedControl`, summary badges / `Clear Log`, flexible `data-tauri-drag-region` spacer (double-click maximize/restore), and right-aligned `<WindowControls />` (concentric `rounded-tr-[11px]` close button hover).
  - `src/components/SettingsModal.tsx`: Increased modal size by ~20% (`768x552` with `max-w-[min(768px,calc(100vw-32px))]` and `max-h-[calc(100vh-32px)]` viewport clamps, `204px` sidebar) for safe layout at `960x640`.
  - Local automated verification results (Brief #04-C):
    - `npx tsc --noEmit`: exit code `0` (`5.96s`).
    - `npm run lint`: exit code `0` (`3.03s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`5.74s` Vite bundle).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-D (Unified Left Control Card & Compact Folder Bar) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src/App.tsx`: Wrapped the left column in a single full-height `<Card>` with the `h-12` `Renamify v0.1.0` identity header inside (matching the right card's top alignment and `border-b` hairline divider, preserving `data-tauri-drag-region` and double-click maximize/restore).
  - `src/components/ScanFilterCard.tsx` & `src/components/ModeOptionsCard.tsx`: Merged both sections into the unified scrollable card body separated by a single crisp `divide-y` hairline border; removed the `Target Folder` heading and converted `Choose Folder` into a compact `38x38` icon-only `FolderOpen` button (`aria-label="Choose Folder"`) beside the breadcrumb/drop path box; moved total file count badge beside `File Categories`.
  - `src/components/ActionFooter.tsx`: Anchored inside the bottom of the unified left card with matching inset background (`bg-[var(--bg-inset)] border-t border-[var(--border-subtle)] px-3.5 py-3`), keeping primary actions pinned at `960x640`.
  - Local automated verification results (Brief #04-D):
    - `npx tsc --noEmit`: exit code `0` (`9.16s`).
    - `npm run lint`: exit code `0` (`3.28s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`9.50s` Vite bundle).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-E (Final Milestone 4 UI Polish, Spacing & Geometry Alignment) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src/App.tsx`: Increased header app icon to `26x26px` with soft `drop-shadow`, updated outer window padding and inter-card gap to `8px` (`gap-2 p-2`), and header padding to `px-3`.
  - `src/components/ScanFilterCard.tsx`: Made `File Categories` collapsed by default with rotating chevron (`CaretRight`), `All`/`None` controls shown when expanded, and filtered rendered chips to non-zero counts only (with muted empty hints).
  - `src/components/ModeOptionsCard.tsx`: Placed the 3 `Suffix Strategy` buttons and a compact square icon-only `Re-shuffle` (`Shuffle`) button on a single horizontal row and removed the separate `"Generate a new random order"` row below.
  - `src/components/WorkspaceRightPane.tsx`: Aligned Preview column headers and virtualized rows via shared `PREVIEW_GRID_CLASS` and `[scrollbar-gutter:stable]`; stripped `[` / `]` brackets when rendering Activity Log tags (`RENAMED`, `SKIPPED`, `FAILED`, `COMPLETED`, `UNDO`) without changing Rust/IPC contracts; added auto-scroll to latest entry on execution completion/cancellation.
  - `src/App.tsx`, `src/components/ScanFilterCard.tsx`, `src/components/ModeOptionsCard.tsx`, `src/components/ActionFooter.tsx`, `src/components/ui/primitives.tsx`, & `src/components/WorkspaceRightPane.tsx`: Unified outer main cards at `12px` (`rounded-[12px]`), inner controls/badges/segmented tracks at `8px` (`rounded-[8px]`), inner card padding at `12px` (`p-3`), and outer gap/padding at `8px` (`gap-2 p-2`).
  - Local automated verification results (Brief #04-E):
    - `npx tsc --noEmit`: exit code `0` (`14.16s`).
    - `npm run lint`: exit code `0` (`6.69s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`13.59s` Vite bundle).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-F (Final Alignment, Unified Card Surface & Divider Cleanup) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src/components/WorkspaceRightPane.tsx`: Eliminated the phantom scrollbar on the Preview column header by moving `ORIGINAL NAME / TARGET NAME / STATUS` inside the virtualized scroll container as a `sticky top-0 z-10 bg-[var(--bg-card)]` row sharing `PREVIEW_GRID_CLASS` for pixel-perfect alignment; matched the Progress footer surface to `bg-[var(--bg-card)]`.
  - `src/components/ActionFooter.tsx`: Matched the `ActionFooter` surface to `bg-[var(--bg-card)]` instead of a tinted footer strip.
  - `src/App.tsx`, `src/components/ScanFilterCard.tsx`, `src/components/ModeOptionsCard.tsx`, `src/components/ActionFooter.tsx`, & `src/components/WorkspaceRightPane.tsx`: Removed all internal horizontal dividers (`border-t`, `border-b`, `divide-y`), keeping only the single subtle `border-b` beneath the left card's app-identity header (`Renamify v0.1.0`), relying on clean spacing (`gap` / `mt-*` / `pt-*`).
  - Local automated verification results (Brief #04-F):
    - `npx tsc --noEmit`: exit code `0` (`6.42s`).
    - `npm run lint`: exit code `0` (`3.25s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`6.46s` Vite bundle).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-G (Layered Inner Surfaces, Expanded File Categories & Target Folder Label) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src/styles/index.css`: Added `--bg-layer` stepped surface token for Light (`#f8f8fa`) and Dark (`#29292c`) themes.
  - `src/components/ScanFilterCard.tsx`: Changed `File Categories` to default **expanded (`true`)** while keeping the chevron collapse toggle and non-zero filter; restored `Target Folder` heading above the compact path bar + icon-only folder picker matching `Rename Mode` typography.
  - `src/components/ModeOptionsCard.tsx` & `src/components/ActionFooter.tsx`: Wrapped `Rename Mode` and `ActionFooter` inside distinct `rounded-[8px]` nested surface layers (`bg-[var(--bg-layer)] border border-[var(--border-subtle)]`).
  - `src/components/WorkspaceRightPane.tsx`: Wrapped both virtualized `Preview` (with matching `bg-[var(--bg-layer)]` sticky header) and `Activity Log` lists inside a distinct `rounded-[8px]` nested inner container (`mx-3 flex-1 overflow-hidden border border-[var(--border-subtle)] bg-[var(--bg-layer)]`).
  - Local automated verification results (Brief #04-G):
    - `npx tsc --noEmit`: exit code `0` (`6.46s`).
    - `npm run lint`: exit code `0` (`3.22s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`6.45s` Vite bundle).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-H (Elevated Same-Color Sub-Layers, Compact Right Tab Bar & Row Dividers) — Automated Checks Verified (Manual Interactive QA Pending):**
  - `src/styles/index.css`, `src/components/ModeOptionsCard.tsx`, & `src/components/ActionFooter.tsx`: Added theme-aware `--shadow-layer` elevation token; switched `Rename Mode` and `ActionFooter` sub-layers to `bg-[var(--bg-card)] shadow-[var(--shadow-layer)] border border-[var(--border-subtle)]` so they read as gently raised same-color layers on top of the left card.
  - `src/components/ui/primitives.tsx` & `src/components/WorkspaceRightPane.tsx`: Added compact `size="xs"` variant (~20% smaller, keeping the smooth sliding pill animation) for the `Preview` / `Activity Log` segmented switcher and matched adjacent summary badges and `Clear Log` button sizing cleanly.
  - `src/components/WorkspaceRightPane.tsx`: Added subtle hairline bottom dividers (`border-b border-[var(--border-subtle)]`, omitted on the last row) between consecutive virtualized rows in both `Preview` and `Activity Log`.
  - Local automated verification results (Brief #04-H):
    - `npx tsc --noEmit`: exit code `0` (`8.52s`).
    - `npm run lint`: exit code `0` (`4.23s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`7.47s` Vite bundle).
    - Confirmed `src-tauri/`, `package.json`, and `src/assets/app-icon.png` remain untouched.
- **Milestone 4-I (Fix `CleanDots` Serde Contract Bug & Final UI Polish) — Frontend + Rust Lib Verified (Full `cargo test` Binary Relink Blocked by Running `renamify.exe`):**
  - `src-tauri/src/core/models.rs` & `src-tauri/src/core/error.rs`: Audited all enums across `src-tauri/src/core/`; added `rename_all_fields = "camelCase"` to `RenameMode` (fixing `missing field 'normalize_spaces'` when selecting `Clean Dots`), `RandomizeStrategy`, and `ValidationError`; added unit test `core::models::tests::rename_mode_serde_uses_camel_case_struct_fields`.
  - `src/App.tsx`, `src/components/ModeOptionsCard.tsx`, & `src/components/ActionFooter.tsx`: Merged `Rename Mode` and `ActionFooter` into one single raised same-color surface container (`bg-[var(--bg-card)] shadow-[var(--shadow-layer)] border border-[var(--border-subtle)] rounded-[8px] flex flex-1 flex-col`) with `ActionFooter` anchored via `mt-auto`.
  - `src/components/ScanFilterCard.tsx`: Updated `File Categories` toggle so the default state displays **all 6 categories** (including count `0`), and clicking the header/chevron hides only count `0` categories while preserving `All`/`None` controls.
  - `src/components/ui/primitives.tsx` & `src/components/WorkspaceRightPane.tsx`: Matched exact outer height (`h-[30px]`) across `Preview / Activity Log` `SegmentedControl` (`size="xs"`), summary badges (`pending` / `skipped` / `invalid`), and `Clear Log` button.
  - Local automated verification results (Brief #04-I):
    - `npx tsc --noEmit`: exit code `0` (`9.43s`).
    - `npm run lint`: exit code `0` (`4.31s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`10.23s` Vite bundle).
    - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`: exit code `0` (after `cargo fmt`).
    - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: exit code `0` (`10.16s`, zero warnings).
    - `cargo test --lib --manifest-path src-tauri/Cargo.toml`: exit code `0` (`0.12s`; `24 passed`, `0 failed`, `0 ignored` — including `rename_mode_serde_uses_camel_case_struct_fields`).
    - Full `cargo test --manifest-path src-tauri/Cargo.toml`: **Blocked** (`os error 5: Access is denied` removing `src-tauri\target\debug\renamify.exe` because the app instance from `npm run tauri dev` was actively running). Close the dev app window and re-run `cargo test` to verify integration test relink.
- **Milestone 4 (including 4-B through 4-I & Manual Interactive QA) — Verified:**
  - All Milestone 4 UI/IPC flows, manual desktop QA, and `#04-I` (`CleanDots` serde contract fix + full `cargo test` relink: `24 passed` unit tests + `12 passed` integration tests = `36 passed`) are verified and pushed to `main` (`9ecb84f`).
- **Milestone 5 (Hardening, Windows Packaging, Release CI & Public-Readiness Docs) — Locally Verified:**
  - `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `.gitignore`, & `scripts/package-release.ps1`: Configured Windows x64 NSIS bundle (`targets: ["nsis"]`, `installMode: "currentUser"`, `installerIcon`/`uninstallerIcon: "icons/icon.ico"`, `publisher`, `copyright`, `shortDescription`, `licenseFile: "../LICENSE"`), added `[profile.release]` (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`), ignored `release-artifacts/`, and authored `scripts/package-release.ps1` with `Set-StrictMode -Version Latest`, `$ErrorActionPreference = "Stop"`, `$ProgressPreference = "SilentlyContinue"`, empty/whitespace `-Version` fallback, 3-manifest version-drift verification (`tauri.conf.json`, `package.json`, `Cargo.toml`), NSIS + Portable `.zip` packaging, and UTF-8 (no BOM, LF) `SHA256SUMS.txt` generation.
  - `.github/workflows/ci.yml` & `.github/workflows/release.yml`: Upgraded CI to Node.js 24-native Actions (`actions/checkout@v7`, `actions/setup-node@v7` with `node-version: 24`, `Swatinem/rust-cache@v2`); created tag-based (`v*`) and `workflow_dispatch` dry-run release workflow using `actions/upload-artifact@v7` (dry-run only), `CHANGELOG.md` section extraction with `--generate-notes` fallback, and explicit 3-file `gh release create` attachment.
  - `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, & `README.md`: Authored verified dependency notices from resolved lockfiles (`package-lock.json` & `cargo metadata`), `[0.1.0]` Keep a Changelog entry, and public-ready README with Windows safety architecture, WebView2 prerequisites, NSIS vs. Portable install instructions, and `Get-FileHash` SHA-256 verification steps.
  - Local verification results (Milestone 5, dynamic `vswhere.exe -all -prerelease` + `vcvars64.bat`):
    - `npx tsc --noEmit`: exit code `0` (`7.41s`).
    - `npm run lint`: exit code `0` (`3.91s`, zero warnings/errors).
    - `npm run build`: exit code `0` (`7.78s`; Vite `6.06s`).
    - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`: exit code `0`.
    - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: exit code `0` (`8.18s`, zero warnings).
    - `cargo test --manifest-path src-tauri/Cargo.toml`: exit code `0` (`24 passed` unit tests + `12 passed` integration tests = `36 passed`, `0 failed`, `0 ignored`).
    - `npm run tauri build`: exit code `0` (`4m 14s`), producing `src-tauri\target\release\renamify.exe` (`4,110,848` bytes) and `src-tauri\target\release\bundle\nsis\Renamify_0.1.0_x64-setup.exe` (`1,805,891` bytes / `1.72 MiB`).
    - `powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1 -Version "   "`: exit code `0`, producing:
      - `Renamify-0.1.0-windows-x64-setup.exe` (`1,805,891` bytes) — SHA-256 `704ea7b2654267930d7c97092dc45681f467d35aea941f3006b838e91ee70677`
      - `Renamify-0.1.0-windows-x64-portable.zip` (`2,055,736` bytes; containing `renamify.exe`, `LICENSE`, `THIRD_PARTY_NOTICES.md`) — SHA-256 `4a68a95ecb669720a1f3ede17990d6008e9e84d4d381fe888aa0e0dee71a37cd`
      - `SHA256SUMS.txt`: independently verified 2/2 `MATCH` via `Get-FileHash -Algorithm SHA256`.
    - Version-drift guard (`-Version v9.9.9`): exit code `1` (confirmed fail-fast).
    - `CHANGELOG.md` section extraction regex for `0.1.0`: `Matched=True` (`2,530` chars).
    - Hygiene & Git safety audit: zero hardcoded local paths or debug logs in `src/` / `src-tauri/src/`, `release-artifacts/` ignored by `.gitignore`, and `src-tauri/icons/app-icon.png` + `src/assets/app-icon.png` untouched.
- **Implemented but unverified:**
  - `.github/workflows/ci.yml` and `.github/workflows/release.yml` remote execution on GitHub Actions `windows-latest` (pending user commit, push, optional `workflow_dispatch` dry-run, and `v0.1.0` tag push).

## In Progress
- None.

## Pending
- User release gate: review working tree, optionally smoke-test packaged `.exe` / `.zip`, commit & push Milestone 5 to `main`, run optional `workflow_dispatch` dry-run, switch GitHub repository visibility to Public, and push tag `v0.1.0`.

## Known Issues
- None. (The prior Milestone 2 `cargo::unused_dependencies` warning for `chrono` was eliminated in Milestone 3.)

### Error Log (5-Field Format)
- **Problem:** Initial `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` in Milestone 1 exited with code `1` (`error: linker 'link.exe' not found`).
- **Root Cause:** Visual Studio Build Tools is installed as a prerelease instance (`Visual Studio 18 BuildTools`), so `vswhere.exe` without `-prerelease` returned `[]`, and `link.exe` is not on the default `PATH`.
- **Attempted Solutions:** Initially searched default `PATH` and ran `vswhere -all -products *` without `-prerelease`, which missed the prerelease Build Tools installation.
- **Resolution:** Resolved! Located the Build Tools installation dynamically via `vswhere.exe -all -prerelease -products * -latest -property installationPath` and initialized `VC\Auxiliary\Build\vcvars64.bat` in the same shell session before running Cargo.
- **Prevention / Notes:** Documented in `AGENTS.md` under Section 7 (`Windows MSVC Toolchain Resolution`). Always resolve MSVC dynamically with `-prerelease` and never hardcode machine-specific drive or installation paths in repository files.

- **Problem:** Initial `scripts/package-release.ps1` execution under non-interactive Windows PowerShell 5.1 exited with code `1` during `Compress-Archive` (`Write-Progress : Win32 internal error "Access is denied" 0x5 occurred while reading the console output buffer`).
- **Root Cause:** `Microsoft.PowerShell.Archive`'s `Compress-Archive` invokes `Write-Progress`, which queries the Win32 console output buffer and fails in headless/sandboxed PowerShell 5.1 hosts when `$ProgressPreference` defaults to `Continue`.
- **Attempted Solutions:** Reproduced under `powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1` with `Set-StrictMode -Version Latest` and `$ErrorActionPreference = "Stop"`.
- **Resolution:** Resolved! Added `$ProgressPreference = "SilentlyContinue"` at the top of `scripts/package-release.ps1`, after which `Compress-Archive` completed cleanly with exit code `0`.
- **Prevention / Notes:** Always set `$ProgressPreference = "SilentlyContinue"` in non-interactive PowerShell packaging/CI scripts that call `Compress-Archive` or `Invoke-WebRequest`.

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
- Review local Milestone 5 working tree changes and optionally smoke-test `release-artifacts/Renamify-0.1.0-windows-x64-setup.exe` or `release-artifacts/Renamify-0.1.0-windows-x64-portable.zip`.
- When ready to release, commit and push Milestone 5 to `main`, optionally run a `workflow_dispatch` dry-run of `.github/workflows/release.yml`, switch the repository to Public, and push tag `v0.1.0`.

## Last Updated
- 2026-12-19

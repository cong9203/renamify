# Changelog

All notable changes to **Renamify** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-19

### Added
- **Three Bulk Rename Modes:**
  - **Randomize Filename:** Configurable optional prefix (with live Windows filename validation), `2–5` character suffix length, `Numeric Only`, `Alphanumeric`, and `Alphabetical` strategies, `Re-shuffle`, per-subfolder or global numeric scope, and configurable suffix letter casing.
  - **Clean Dots:** Replaces dots, underscores, and hyphens in filename stems with spaces while preserving compound extensions (such as `.tar.gz`), with an optional **Normalize Spaces** pass.
  - **Case Converter:** Converts filename stems across five styles (`Title Case`, `Sentence case`, `lowercase`, `UPPERCASE`, `snake_case`) using Unicode-aware grapheme segmentation.
- **Windows-Safe Rust Execution Engine:**
  - Pure lexical `\\?\` extended-length path normalization for long Windows paths and UNC shares.
  - Deterministic Windows directory scanner with optional subfolder recursion, six file category filters, optional Windows Hidden file inclusion, and strict skipping of OS system files and symbolic links.
  - Per-folder case-insensitive collision resolution (`Skip` or Windows-style `AutoSuffix` `(1)`).
  - Strict two-phase safe rename execution (`Original -> tmp_<uuid> -> Target`) using `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING` to prevent silent overwrites, supporting case-only renames and rename cycles safely.
  - Cooperative mid-batch cancellation with automatic temporary-file rollback.
  - Single-level **Undo Last Batch** reusing the same two-phase safe execution pipeline.
  - Atomic **Crash Recovery Journal** (`%APPDATA%\Renamify\recovery_journal.json`) with startup inspection and non-clobbering restoration.
- **Desktop Workspace & Settings:**
  - Frameless native Windows desktop interface built with Tauri v2, React 19, and locally bundled `Inter` and `JetBrains Mono` variable fonts.
  - Light, Dark, and System theme modes with 6 curated accent colors persisted to `%APPDATA%\Renamify\settings.json`.
  - Virtualized **Preview** and streaming **Activity Log** powered by `@tanstack/react-virtual` and `requestAnimationFrame`-batched Tauri IPC channels.
  - Native folder drag-and-drop, execution lock guards, and blocking startup crash-recovery dialog.
- **Windows x64 Distribution & CI:**
  - Per-user Windows x64 **NSIS Installer** (`.exe`), **Portable Archive** (`.zip`), and `SHA256SUMS.txt` checksum generation via `scripts/package-release.ps1`.
  - GitHub Actions CI and tag-based Release workflows running on Node.js 24-native Actions (`windows-latest`).

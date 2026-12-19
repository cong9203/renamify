# Renamify

**Renamify** is a fast, safe bulk file renaming utility for **Windows 10** and **Windows 11**, built with **Rust + Tauri v2** and **React + TypeScript**.

All scanning, planning, collision detection, renaming, undo, and crash-recovery logic executes natively in Rust, paired with a responsive, virtualized desktop workspace.

---

## Key Features

- **Three Dedicated Rename Modes**
  - **Randomize Filename:** Assign randomized `Numeric Only`, `Alphanumeric`, or `Alphabetical` suffixes (`2–5` characters) with an optional validated prefix, one-click `Re-shuffle`, configurable letter casing, and per-subfolder or global numeric numbering.
  - **Clean Dots:** Clean `.`, `_`, and `-` separators in filename stems while preserving standard and compound extensions (e.g., `.tar.gz`), with optional **Normalize Spaces**.
  - **Case Converter:** Convert filename stems to `Title Case`, `Sentence case`, `lowercase`, `UPPERCASE`, or `snake_case` using Unicode grapheme segmentation.
- **Live Virtualized Preview & Activity Log:** Inspect every planned rename (`Original Name → Target Name`, `Pending` / `Skipped` / `Invalid`) and monitor real-time streaming execution logs (`RENAMED`, `SKIPPED`, `FAILED`, `COMPLETED`, `UNDO`) smoothly across large folders.
- **Smart Scanning & Category Filters:** Pick a folder via the native dialog or drag-and-drop onto the window, toggle **Include Subfolders**, and filter across six file categories (`Images`, `Videos`, `Audio`, `Documents`, `Archives`, `Other`).
- **Customizable Appearance & Settings:** Choose `System`, `Light`, or `Dark` themes, 6 curated accent colors, collision behavior (`Skip` or `Auto-suffix (1)`), and hidden-file scanning — automatically persisted to `%APPDATA%\Renamify\settings.json`.

---

## Windows Safety Architecture

Renamify is engineered to protect your files against common Windows filesystem hazards:

- **Two-Phase Safe Execution (`Original → Temporary → Target`):** Every batch stages files through unique temporary names before committing final targets, making case-only renames (`photo.jpg → PHOTO.jpg`) and filename swaps/cycles (`a.txt ↔ b.txt`) completely safe on case-insensitive NTFS volumes.
- **Non-Clobbering OS Renames:** File moves invoke Win32 `MoveFileExW` *without* `MOVEFILE_REPLACE_EXISTING`, guaranteeing an unexpected file at the destination is never silently overwritten.
- **Extended-Length Path Support:** Paths are lexically normalized to `\\?\` (and `\\?\UNC\`) extended-length form to avoid Windows `MAX_PATH` (`260`-character) failures.
- **Protected File Skipping:** Windows `SYSTEM` files and symbolic links are always skipped; `HIDDEN` files are excluded by default unless explicitly enabled in Settings.
- **Single-Level Undo & Crash Recovery Journal:** Revert the most recent batch through the same two-phase engine, or recover safely if power loss or an unexpected exit interrupts an in-progress batch.

---

## System Requirements

- **Operating System:** Windows 10 (64-bit) or Windows 11 (64-bit)
- **Runtime:** [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (pre-installed on Windows 11 and modern Windows 10 installations)

---

## Installation (Windows x64)

Download the latest release assets from the GitHub Releases page:

| Package | Filename | Best For |
| :--- | :--- | :--- |
| **NSIS Installer** | `Renamify-<version>-windows-x64-setup.exe` | Standard per-user installation with Start Menu shortcut and Windows Apps & Features uninstaller (no administrator privileges required). |
| **Portable Archive** | `Renamify-<version>-windows-x64-portable.zip` | Zero-install usage: extract `renamify.exe`, `LICENSE`, and `THIRD_PARTY_NOTICES.md` to any folder and run directly. |

> **Note:** Settings and crash-recovery journals are stored in `%APPDATA%\Renamify\` for both the installer and portable distributions.

### Verify Download Checksums (SHA-256)

Download `SHA256SUMS.txt` alongside your installer or portable archive, then verify in PowerShell:

```powershell
Get-FileHash .\Renamify-0.1.0-windows-x64-setup.exe -Algorithm SHA256
Get-FileHash .\Renamify-0.1.0-windows-x64-portable.zip -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

Confirm that the lowercase SHA-256 hash matches the corresponding line in `SHA256SUMS.txt`.

---

## Build from Source

### Prerequisites
- **Node.js** 24+ (or current LTS) and **npm**
- **Rust** (`stable`, `x86_64-pc-windows-msvc`) with `rustfmt` and `clippy`
- **Visual Studio Build Tools** ("Desktop development with C++" workload)
- **Microsoft Edge WebView2 Runtime**

### Development & Verification

```powershell
# Install frontend dependencies
npm ci

# Launch desktop app in development mode
npm run tauri dev

# Frontend quality checks
npx tsc --noEmit
npm run lint
npm run build

# Rust quality checks & tests
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

### Build Windows Release Packages

```powershell
# Build release binary and NSIS installer
npm run tauri build

# Package NSIS .exe, Portable .zip, and SHA256SUMS.txt into release-artifacts/
powershell -ExecutionPolicy Bypass -File .\scripts\package-release.ps1
```

> If `cargo` reports `linker 'link.exe' not found`, run from a **x64 Native Tools Command Prompt for VS** or initialize `vcvars64.bat` from your Visual Studio Build Tools installation discovered via `vswhere.exe`.

---

## Documentation & License

- [Changelog](CHANGELOG.md)
- [Third-Party Notices](THIRD_PARTY_NOTICES.md)
- [License](LICENSE) — MIT License, Copyright (c) 2026 Cong Tran

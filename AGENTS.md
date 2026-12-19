# AGENTS.md — Engineering Rules for Renamify

## 1. Architecture Boundary (Rust-First)
- **100% of business and file system logic** lives in Rust under `src-tauri/src/core/` (scanning, path normalization, planning, collision handling, two-phase renaming, Undo, Crash Recovery Journal, and Settings).
- The React/TypeScript frontend handles **UI state, rendering, and IPC only** (`invoke` + `tauri::ipc::Channel` batched via `requestAnimationFrame`). Never implement rename algorithms or file system mutations in TypeScript.

## 2. TypeScript & Dependency Discipline
- Keep TypeScript in `"strict": true` mode with zero `tsc --noEmit` errors and zero ESLint errors.
- Do **not** add extra Rust crates or npm packages beyond the approved baseline without explaining why and obtaining explicit user approval.
- Bundle typography locally via Fontsource (`Inter` and `JetBrains Mono`). Never add external CDN font requests.

## 3. Asset Protection
- Never overwrite or delete `src-tauri/icons/app-icon.png` or `src/assets/app-icon.*` if present.
- When generating default Tauri icons from a temporary PNG, delete the temporary PNG immediately afterward.

## 4. Honest Verification Policy
- Never mark a check, test, or deliverable as **Verified** unless the exact command was run locally in this session and its real exit code and output were confirmed.
- Clearly distinguish between **Verified**, **Implemented but unverified**, **Pending**, and **Blocked**.

## 5. Git Safety Rules
- Never run `git push --force`, `git reset --hard`, delete branches, rewrite history, change repository visibility, or publish GitHub releases without explicit user approval.
- Do not create commits, add remotes, or push unless explicitly instructed.

## 6. `PROGRESS.md` Update Discipline
- Keep `PROGRESS.md` accurate at the end of every milestone or significant task, preserving all 10 mandatory sections.
- Record non-trivial errors using the 5-field format: `Problem`, `Root Cause`, `Attempted Solutions`, `Resolution`, `Prevention / Notes`.

## 7. Windows MSVC Toolchain Resolution
- If `cargo` reports `linker 'link.exe' not found` on Windows, resolve Visual Studio / Build Tools dynamically via `vswhere.exe -all -prerelease -products * -latest -property installationPath` and initialize `VC\Auxiliary\Build\vcvars64.bat` in the same shell session before running Cargo commands.
- Never hardcode machine-specific drive or installation paths in repository files, scripts, or docs.

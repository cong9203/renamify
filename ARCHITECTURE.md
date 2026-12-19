# Renamify Architecture

## 1. Overview
Renamify (`v0.1.0`, `com.renamify.app`) is a Windows 10/11 desktop bulk file renaming utility built with **Rust + Tauri v2** and **React 19 + TypeScript (strict) + Vite + Tailwind CSS v4**.

## 2. Backend Module Layout (`src-tauri/src/core/`)
All core domain logic resides in Rust:

| Module | Responsibility | Target Milestone |
| :--- | :--- | :--- |
| `error.rs` | Shared error types (`thiserror`) | Milestone 2 |
| `models.rs` | Core domain models shared across core and IPC | Milestone 2 |
| `path_utils.rs` | Windows `\\?\` extended-length path handling and normalization | Milestone 2 |
| `scanner.rs` | Recursive/flat file system scanning and filtering | Milestone 2 |
| `planner.rs` | Rename planning (Modes 1–3) and collision resolution | Milestone 2 |
| `executor.rs` | Two-phase rename execution engine | Milestone 3 |
| `undo.rs` | Undo stack and inverse rename operations | Milestone 3 |
| `recovery.rs` | Crash recovery journal persistence (`recovery_journal.json`) | Milestone 3 |
| `settings.rs` | Application settings persistence (`settings.json`) | Milestone 3 |

## 3. IPC Contract Boundaries
- **Commands (`invoke`)**: Request/response operations (folder selection, scan trigger, plan preview, execute rename, undo, load/save settings).
- **Streaming Events (`tauri::ipc::Channel`)**: High-volume progress updates during scanning and execution, batched on the frontend via `requestAnimationFrame` to avoid excessive React re-renders.
- **Capabilities (`src-tauri/capabilities/default.json`)**: Least-privilege permissions scoped strictly to window `"main"` (`core:event:allow-listen`, `core:event:allow-unlisten`, window controls, dragging, and `dialog:default`).

## 4. Persistent Data Directory
User data is stored under `%APPDATA%\Renamify\`:
- `settings.json` — persisted user preferences and defaults.
- `recovery_journal.json` — atomic crash-recovery journal for interrupted two-phase rename batches.

## 5. Windows Long Paths (`longPathAware` & `\\?\`)
- `src-tauri/build.rs` embeds a complete Windows application manifest via `tauri_build::WindowsAttributes::new().app_manifest(...)` containing:
  - `Microsoft.Windows.Common-Controls` v6 dependency
  - `trustInfo` (`requestedExecutionLevel level="asInvoker"`)
  - `compatibility` GUID for Windows 10 and Windows 11
  - `<longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>`
- In Milestone 2, `src-tauri/src/core/path_utils.rs` will additionally normalize paths with the `\\?\` extended-length prefix for file system APIs where needed to safely handle paths exceeding `MAX_PATH` (260 characters).

## 6. Frontend Responsibilities (`src/`)
- `src/components/Titlebar.tsx` — compact `36px` custom titlebar with dynamic `src/assets/app-icon.{png,svg,webp}` loading (with inline SVG fallback), native drag region, and Windows Minimize/Maximize/Restore/Close controls.
- `src/styles/index.css` — Tailwind CSS v4 entry point with locally bundled `@fontsource-variable/inter` and `@fontsource-variable/jetbrains-mono` (`tabular-nums` on `.font-mono`).
- `src/stores/` — Zustand UI state (Milestone 4).
- **Solid window surface:** `decorations: false`, `transparent: false`, solid `#f5f5f7` / `#ffffff` surfaces (no Windows Mica/Acrylic translucency).

## 7. Custom Icon Workflow
If `src-tauri/icons/app-icon.png` is provided, regenerate the Tauri bundle icon set without modifying the source file:
```powershell
npx tauri icon src-tauri/icons/app-icon.png
```

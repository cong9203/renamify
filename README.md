# Renamify

Windows 10/11 bulk file renaming desktop utility built with **Rust + Tauri v2** and **React + TypeScript + Vite + Tailwind CSS v4**.

> **Status:** Milestone 1 (Project Scaffold, Foundational Docs & CI) — application shell only. Core renaming, scanning, recovery, and workspace features arrive in Milestones 2–4.

## Tech Stack
- **Desktop shell & backend:** Rust, Tauri v2 (`tauri-plugin-dialog`), `serde`, `serde_json`, `walkdir`, `uuid`, `rand`, `thiserror`, `chrono`, `unicode-segmentation`
- **Frontend:** React 19, TypeScript (strict), Vite, Tailwind CSS v4 (`@tailwindcss/vite`), Zustand, `@tanstack/react-virtual`, `@phosphor-icons/react`
- **Typography (bundled locally):** `Inter Variable`, `JetBrains Mono Variable` (`tabular-nums`) via Fontsource
- **Quality & CI:** ESLint, `tsc --noEmit`, `cargo fmt`, `cargo clippy`, `cargo test`, GitHub Actions (`windows-latest`)

## Windows Development Prerequisites
- **Node.js** (LTS / v20+) and **npm**
- **Rust** (`stable`, `x86_64-pc-windows-msvc`) with `rustfmt` and `clippy`
- **WebView2 Runtime** (pre-installed on Windows 11 and current Windows 10)
- **MSVC Build Tools** ("Desktop development with C++")

## Development Commands
```powershell
# Install frontend dependencies
npm ci

# Run desktop app in development mode
npm run tauri dev

# Code-hygiene verification
npx tsc --noEmit
npm run lint
npm run build

# Rust verification (from src-tauri/)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Custom Bundle Icons
To regenerate Tauri bundle icons from a custom source icon without overwriting it:
```powershell
npx tauri icon src-tauri/icons/app-icon.png
```
For the custom titlebar icon, place `app-icon.png`, `app-icon.svg`, or `app-icon.webp` inside `src/assets/`.

## License
MIT © 2026 Cong Tran

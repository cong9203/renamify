import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderPlus } from "@phosphor-icons/react";
import { ActionFooter } from "./components/ActionFooter";
import { CrashRecoveryDialog } from "./components/CrashRecoveryDialog";
import { ModeOptionsCard } from "./components/ModeOptionsCard";
import { ScanFilterCard } from "./components/ScanFilterCard";
import { SettingsModal } from "./components/SettingsModal";
import { Card } from "./components/ui/primitives";
import { WorkspaceRightPane } from "./components/WorkspaceRightPane";
import { toggleWindowMaximize } from "./lib/window";
import { useAppStore } from "./stores/useAppStore";

const iconModules = import.meta.glob<string>(
  "./assets/app-icon.{png,svg,webp}",
  {
    eager: true,
    import: "default",
  },
);

const appIconSrc = Object.values(iconModules)[0] ?? null;

export function App() {
  const settings = useAppStore((s) => s.settings);
  const settingsLoaded = useAppStore((s) => s.settingsLoaded);
  const initializeApp = useAppStore((s) => s.initializeApp);
  const [isDraggingOver, setIsDraggingOver] = useState(false);
  const windowShownRef = useRef(false);

  // Initialize settings, undo availability, and crash recovery journal once on mount.
  useEffect(() => {
    void initializeApp();
  }, [initializeApp]);

  // Apply ThemePreference (`system` | `light` | `dark`) and AccentColor tokens to `:root`.
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.accent = settings.accentColor;

    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    const applyTheme = () => {
      const resolved =
        settings.theme === "system"
          ? mediaQuery.matches
            ? "dark"
            : "light"
          : settings.theme;
      root.dataset.theme = resolved;
    };

    applyTheme();

    if (settings.theme === "system") {
      mediaQuery.addEventListener("change", applyTheme);
      return () => mediaQuery.removeEventListener("change", applyTheme);
    }
    return undefined;
  }, [settings.theme, settings.accentColor]);

  // Reveal the native window only after React has mounted and theme tokens are applied,
  // eliminating the WebView2 startup white flash (with a safe fallback timer).
  useEffect(() => {
    if (windowShownRef.current) {
      return undefined;
    }

    const reveal = () => {
      if (windowShownRef.current) {
        return;
      }
      windowShownRef.current = true;
      void getCurrentWindow()
        .show()
        .catch(() => {
          // Ignore outside Tauri runtime (e.g., plain browser preview).
        });
    };

    if (settingsLoaded) {
      let innerFrame = 0;
      const outerFrame = window.requestAnimationFrame(() => {
        innerFrame = window.requestAnimationFrame(reveal);
      });
      return () => {
        window.cancelAnimationFrame(outerFrame);
        if (innerFrame) {
          window.cancelAnimationFrame(innerFrame);
        }
      };
    }

    const fallbackTimer = window.setTimeout(reveal, 350);
    return () => window.clearTimeout(fallbackTimer);
  }, [settingsLoaded]);

  // Native Tauri v2 folder Drag & Drop listener with Execution Lock & modal guards.
  useEffect(() => {
    let mounted = true;
    let unlisten: (() => void) | undefined;

    const canAcceptDrop = () => {
      const state = useAppStore.getState();
      const recoveryBlocking = Boolean(
        state.recoveryReport ||
          (state.recoveryStatus &&
            (state.recoveryStatus.hasPendingRecovery ||
              state.recoveryStatus.journalCorrupted)),
      );
      return !state.isExecuting && !state.isSettingsOpen && !recoveryBlocking;
    };

    try {
      getCurrentWebview()
        .onDragDropEvent((event) => {
          if (!mounted) {
            return;
          }
          const payload = event.payload;
          if (payload.type === "enter" || payload.type === "over") {
            setIsDraggingOver(canAcceptDrop());
          } else if (payload.type === "leave") {
            setIsDraggingOver(false);
          } else if (payload.type === "drop") {
            setIsDraggingOver(false);
            if (!canAcceptDrop()) {
              return;
            }
            const paths = payload.paths ?? [];
            if (paths.length === 0) {
              return;
            }
            if (paths.length > 1) {
              useAppStore
                .getState()
                .setScanError(
                  "Please drop a single folder at a time instead of multiple items.",
                );
              return;
            }
            void useAppStore.getState().loadFolder(paths[0]);
          }
        })
        .then((dispose) => {
          if (mounted) {
            unlisten = dispose;
          } else {
            dispose();
          }
        })
        .catch(() => {
          // Ignore outside Tauri runtime (e.g., plain browser preview).
        });
    } catch {
      // Ignore outside Tauri runtime.
    }

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, []);

  return (
    <div className="relative flex h-screen w-screen overflow-hidden bg-[var(--bg-window)] text-[var(--text-primary)]">
      {/* Full-Height Split-View Workspace (responsive from 960x640 to maximized) */}
      <main className="flex min-h-0 flex-1 gap-2 overflow-hidden p-2">
        {/* Left Unified Control Card: aligned header + scrollable body + pinned ActionFooter */}
        <aside className="flex min-h-0 w-[348px] shrink-0 flex-col lg:w-[384px]">
          <Card className="flex min-h-0 flex-1 flex-col overflow-hidden">
            <header
              data-tauri-drag-region
              onDoubleClick={toggleWindowMaximize}
              className="flex h-12 shrink-0 select-none items-center gap-2.5 border-b border-[var(--border-subtle)] px-3"
            >
              {appIconSrc ? (
                <img
                  src={appIconSrc}
                  alt="Renamify"
                  className="pointer-events-none h-[26px] w-[26px] shrink-0 rounded-[6px] object-contain drop-shadow-[0_1px_2px_rgba(0,0,0,0.18)]"
                />
              ) : (
                <svg
                  aria-hidden="true"
                  viewBox="0 0 24 24"
                  className="pointer-events-none h-[26px] w-[26px] shrink-0 text-[var(--accent)] drop-shadow-[0_1px_2px_rgba(0,0,0,0.16)]"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2.2"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                >
                  <rect x="3" y="3" width="18" height="18" rx="4" />
                  <path d="M8 9h8" />
                  <path d="M8 13h5" />
                  <path d="M14 16l2 2 3-4" />
                </svg>
              )}
              <div data-tauri-drag-region className="flex min-w-0 items-baseline gap-2">
                <span
                  data-tauri-drag-region
                  className="truncate text-[16px] font-semibold tracking-[-0.02em] text-[var(--text-primary)]"
                >
                  Renamify
                </span>
                <span
                  data-tauri-drag-region
                  className="font-mono text-[11.5px] text-[var(--text-tertiary)]"
                >
                  v0.1.0
                </span>
              </div>
            </header>

            <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
              <ScanFilterCard />
              <div className="mx-3 mb-3 mt-2 flex flex-1 flex-col rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-[var(--shadow-layer)]">
                <ModeOptionsCard />
                <ActionFooter />
              </div>
            </div>
          </Card>
        </aside>

        {/* Right Full-Height Card: Integrated Header + Virtualized Preview/Log + Progress Bar */}
        <section className="flex min-h-0 min-w-0 flex-1 flex-col">
          <WorkspaceRightPane />
        </section>
      </main>

      {/* Drag & Drop Visual Indicator Overlay */}
      {isDraggingOver && (
        <div className="modal-backdrop pointer-events-none fixed inset-0 z-30 flex items-center justify-center p-6">
          <div className="flex flex-col items-center gap-2 rounded-[16px] border-2 border-dashed border-[var(--accent)] bg-[var(--bg-card)] px-10 py-8 text-center shadow-[var(--shadow-modal)]">
            <div className="flex h-12 w-12 items-center justify-center rounded-[12px] bg-[var(--accent-soft)] text-[var(--accent)]">
              <FolderPlus size={28} weight="duotone" />
            </div>
            <p className="text-[15px] font-semibold text-[var(--text-primary)]">
              Drop Folder to Scan
            </p>
            <p className="text-[13px] text-[var(--text-secondary)]">
              Release to load files into Renamify
            </p>
          </div>
        </div>
      )}

      <SettingsModal />
      <CrashRecoveryDialog />
    </div>
  );
}

export default App;

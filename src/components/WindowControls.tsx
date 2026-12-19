import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, GearSix, Minus, Square, X } from "@phosphor-icons/react";
import { toggleWindowMaximize } from "../lib/window";
import { useAppStore } from "../stores/useAppStore";

export function WindowControls() {
  const [isMaximized, setIsMaximized] = useState(false);
  const isExecuting = useAppStore((s) => s.isExecuting);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);

  useEffect(() => {
    const appWindow = getCurrentWindow();
    let mounted = true;

    const syncMaximized = async () => {
      try {
        const maximized = await appWindow.isMaximized();
        if (mounted) {
          setIsMaximized(maximized);
        }
      } catch {
        // Ignore outside Tauri runtime (e.g., plain browser preview).
      }
    };

    void syncMaximized();

    let unlisten: (() => void) | undefined;
    appWindow
      .onResized(() => {
        void syncMaximized();
      })
      .then((dispose) => {
        if (mounted) {
          unlisten = dispose;
        } else {
          dispose();
        }
      })
      .catch(() => {
        // Ignore outside Tauri runtime.
      });

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, []);

  const handleMinimize = () => {
    void getCurrentWindow().minimize();
  };

  const handleClose = () => {
    if (isExecuting) {
      return;
    }
    void getCurrentWindow().close();
  };

  return (
    <div className="flex h-full shrink-0 items-center">
      <button
        type="button"
        onClick={() => setSettingsOpen(true)}
        disabled={isExecuting}
        aria-label="Settings"
        title={isExecuting ? "Settings locked during active operation" : "Settings"}
        className={`mr-1 flex h-8 w-8 items-center justify-center rounded-[7px] transition-colors ${
          isExecuting
            ? "cursor-not-allowed text-[var(--text-disabled)]"
            : "cursor-pointer text-[var(--text-secondary)] hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)] active:bg-[var(--bg-control-active)]"
        }`}
      >
        <GearSix size={17} weight="regular" />
      </button>

      <div className="mx-0.5 h-4 w-px bg-[var(--border-subtle)]" />

      <div className="flex h-full items-stretch">
        <button
          type="button"
          onClick={handleMinimize}
          aria-label="Minimize"
          title="Minimize"
          className="flex w-10 cursor-pointer items-center justify-center text-[var(--text-primary)] transition-colors hover:bg-[var(--bg-control-hover)] active:bg-[var(--bg-control-active)]"
        >
          <Minus size={15} weight="regular" />
        </button>

        <button
          type="button"
          onClick={toggleWindowMaximize}
          aria-label={isMaximized ? "Restore" : "Maximize"}
          title={isMaximized ? "Restore" : "Maximize"}
          className="flex w-10 cursor-pointer items-center justify-center text-[var(--text-primary)] transition-colors hover:bg-[var(--bg-control-hover)] active:bg-[var(--bg-control-active)]"
        >
          {isMaximized ? (
            <Copy size={13} weight="regular" />
          ) : (
            <Square size={13} weight="regular" />
          )}
        </button>

        <button
          type="button"
          onClick={handleClose}
          disabled={isExecuting}
          aria-label="Close"
          title={
            isExecuting
              ? "Cancel active operation before closing"
              : "Close"
          }
          className={`flex w-10 items-center justify-center rounded-tr-[11px] transition-colors ${
            isExecuting
              ? "cursor-not-allowed text-[var(--text-disabled)]"
              : "cursor-pointer text-[var(--text-primary)] hover:bg-[#c42b1c] hover:text-white active:bg-[#a82417]"
          }`}
        >
          <X size={15} weight="regular" />
        </button>
      </div>
    </div>
  );
}

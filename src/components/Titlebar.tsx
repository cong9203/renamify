import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, Copy, X } from "@phosphor-icons/react";

const iconModules = import.meta.glob<string>(
  "../assets/app-icon.{png,svg,webp}",
  {
    eager: true,
    import: "default",
  },
);

const appIconSrc = Object.values(iconModules)[0] ?? null;

export function Titlebar() {
  const [isMaximized, setIsMaximized] = useState(false);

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

  const handleToggleMaximize = () => {
    void getCurrentWindow().toggleMaximize();
  };

  const handleClose = () => {
    void getCurrentWindow().close();
  };

  return (
    <header className="flex h-9 w-full shrink-0 select-none items-center justify-between border-b border-[#e5e5ea] bg-[#f5f5f7] text-[#1d1d1f]">
      <div
        data-tauri-drag-region
        onDoubleClick={handleToggleMaximize}
        className="flex h-full min-w-0 flex-1 items-center gap-2 pl-3 pr-2"
      >
        {appIconSrc ? (
          <img
            src={appIconSrc}
            alt="Renamify"
            className="pointer-events-none h-4 w-4 rounded-[3px] object-contain"
          />
        ) : (
          <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            className="pointer-events-none h-4 w-4 shrink-0 text-[#0071e3]"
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
        <span
          data-tauri-drag-region
          className="truncate text-[12px] font-medium tracking-[-0.01em] text-[#1d1d1f]"
        >
          Renamify
        </span>
      </div>

      <div className="flex h-full shrink-0 items-stretch">
        <button
          type="button"
          onClick={handleMinimize}
          aria-label="Minimize"
          title="Minimize"
          className="flex w-11 items-center justify-center text-[#1d1d1f] transition-colors hover:bg-black/6 active:bg-black/10"
        >
          <Minus size={14} weight="regular" />
        </button>

        <button
          type="button"
          onClick={handleToggleMaximize}
          aria-label={isMaximized ? "Restore" : "Maximize"}
          title={isMaximized ? "Restore" : "Maximize"}
          className="flex w-11 items-center justify-center text-[#1d1d1f] transition-colors hover:bg-black/6 active:bg-black/10"
        >
          {isMaximized ? (
            <Copy size={12} weight="regular" />
          ) : (
            <Square size={12} weight="regular" />
          )}
        </button>

        <button
          type="button"
          onClick={handleClose}
          aria-label="Close"
          title="Close"
          className="flex w-11 items-center justify-center text-[#1d1d1f] transition-colors hover:bg-[#c42b1c] hover:text-white active:bg-[#a82417]"
        >
          <X size={14} weight="regular" />
        </button>
      </div>
    </header>
  );
}

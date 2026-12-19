import { useEffect, useState } from "react";
import {
  Check,
  FolderSimple,
  Info,
  Palette,
  SlidersHorizontal,
  WarningCircle,
  X,
} from "@phosphor-icons/react";
import { useAppStore } from "../stores/useAppStore";
import {
  ACCENT_COLOR_OPTIONS,
  type CollisionHandling,
  type NumericScope,
  type RandomSuffixCase,
  type ThemePreference,
} from "../types/ipc";
import { OvalToggle, SegmentedControl } from "./ui/primitives";

type SettingsSection = "appearance" | "renaming" | "scanning" | "about";

const NAV_ITEMS: readonly {
  id: SettingsSection;
  label: string;
  icon: typeof Palette;
}[] = [
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "renaming", label: "Renaming", icon: SlidersHorizontal },
  { id: "scanning", label: "Scanning", icon: FolderSimple },
  { id: "about", label: "About", icon: Info },
];

const THEME_OPTIONS: readonly { value: ThemePreference; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const NUMERIC_SCOPE_OPTIONS: readonly { value: NumericScope; label: string }[] = [
  { value: "perFolder", label: "Per-folder" },
  { value: "global", label: "Global" },
];

const COLLISION_OPTIONS: readonly { value: CollisionHandling; label: string }[] = [
  { value: "skip", label: "Skip" },
  { value: "autoSuffix", label: "Auto-suffix" },
];

const SUFFIX_CASE_OPTIONS: readonly { value: RandomSuffixCase; label: string }[] = [
  { value: "lowercase", label: "Lowercase" },
  { value: "uppercase", label: "Uppercase" },
  { value: "mixed", label: "Mixed" },
];

export function SettingsModal() {
  const isOpen = useAppStore((s) => s.isSettingsOpen);
  const isExecuting = useAppStore((s) => s.isExecuting);
  const settings = useAppStore((s) => s.settings);
  const settingsError = useAppStore((s) => s.settingsError);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const clearSettingsError = useAppStore((s) => s.clearSettingsError);

  const [section, setSection] = useState<SettingsSection>("appearance");

  useEffect(() => {
    if (!isOpen) {
      return;
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSettingsOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, setSettingsOpen]);

  if (!isOpen) {
    return null;
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Settings"
      className="modal-backdrop fixed inset-0 z-40 flex items-center justify-center p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          setSettingsOpen(false);
        }
      }}
    >
      <div className="flex h-[552px] max-h-[calc(100vh-32px)] w-full max-w-[min(768px,calc(100vw-32px))] overflow-hidden rounded-[16px] border border-[var(--border-strong)] bg-[var(--bg-card)] shadow-[var(--shadow-modal)]">
        {/* macOS System Settings Sidebar */}
        <aside className="flex w-[204px] shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)] p-3.5">
          <div className="mb-3 px-2 pt-0.5 text-[11.5px] font-semibold uppercase tracking-[0.05em] text-[var(--text-tertiary)]">
            Settings
          </div>
          <nav className="space-y-1">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = section === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSection(item.id)}
                  className={`flex w-full cursor-pointer items-center gap-2.5 rounded-[8px] px-2.5 py-2 text-[13.5px] font-medium transition-colors ${
                    active
                      ? "bg-[var(--accent)] text-[var(--accent-fg)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  <Icon size={17} weight={active ? "fill" : "regular"} />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>
        </aside>

        {/* Right Content Pane */}
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-5 py-3.5">
            <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-[var(--text-primary)]">
              {NAV_ITEMS.find((i) => i.id === section)?.label}
            </h2>
            <button
              type="button"
              onClick={() => setSettingsOpen(false)}
              aria-label="Close Settings"
              className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-[8px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)]"
            >
              <X size={17} />
            </button>
          </div>

          {settingsError && (
            <div
              role="alert"
              className="mx-5 mt-3 flex items-start gap-2 rounded-[8px] border border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] px-3 py-2 text-[11.5px] text-[var(--status-danger-fg)]"
            >
              <WarningCircle size={14} weight="fill" className="mt-0.5 shrink-0" />
              <span className="min-w-0 flex-1">{settingsError}</span>
              <button
                type="button"
                onClick={clearSettingsError}
                aria-label="Dismiss error"
                className="shrink-0 cursor-pointer rounded p-0.5 opacity-75 hover:opacity-100"
              >
                <X size={12} />
              </button>
            </div>
          )}

          <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
            {/* Appearance */}
            {section === "appearance" && (
              <div className="space-y-4">
                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3.5">
                  <div className="mb-2.5 flex items-center justify-between gap-3">
                    <div>
                      <div className="text-[13.5px] font-medium text-[var(--text-primary)]">
                        Theme
                      </div>
                      <p className="text-[12px] text-[var(--text-tertiary)]">
                        Follow Windows color scheme or lock Light / Dark mode
                      </p>
                    </div>
                  </div>
                  <SegmentedControl<ThemePreference>
                    options={THEME_OPTIONS}
                    value={settings.theme}
                    onChange={(theme) => void updateSettings({ theme })}
                    disabled={isExecuting}
                    fullWidth
                    size="sm"
                    ariaLabel="Theme"
                  />
                </div>

                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3.5">
                  <div className="mb-2.5">
                    <div className="text-[13.5px] font-medium text-[var(--text-primary)]">
                      Accent Color
                    </div>
                    <p className="text-[12px] text-[var(--text-tertiary)]">
                      Used for primary actions, active filters, toggles, and progress
                    </p>
                  </div>
                  <div className="grid grid-cols-3 gap-2">
                    {ACCENT_COLOR_OPTIONS.map((opt) => {
                      const active = settings.accentColor === opt.value;
                      return (
                        <button
                          key={opt.value}
                          type="button"
                          disabled={isExecuting}
                          onClick={() =>
                            void updateSettings({ accentColor: opt.value })
                          }
                          className={`flex items-center gap-2 rounded-[8px] border px-2.5 py-2 text-[13px] font-medium transition-colors ${
                            isExecuting ? "cursor-not-allowed opacity-55" : "cursor-pointer"
                          } ${
                            active
                              ? "border-[var(--accent)] bg-[var(--bg-card)] text-[var(--text-primary)]"
                              : "border-[var(--border-subtle)] bg-[var(--bg-card)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]"
                          }`}
                        >
                          <span
                            className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full text-white"
                            style={{ backgroundColor: opt.swatch }}
                          >
                            {active && <Check size={11} weight="bold" />}
                          </span>
                          <span className="truncate">{opt.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            )}

            {/* Renaming */}
            {section === "renaming" && (
              <div className="space-y-3.5">
                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3.5">
                  <div className="mb-2">
                    <div className="text-[13.5px] font-medium text-[var(--text-primary)]">
                      Numeric Subfolder Scope
                    </div>
                    <p className="text-[12px] text-[var(--text-tertiary)]">
                      Controls whether Mode 1 Numeric Only resets numbering per subfolder or counts globally
                    </p>
                  </div>
                  <SegmentedControl<NumericScope>
                    options={NUMERIC_SCOPE_OPTIONS}
                    value={settings.numericScope}
                    onChange={(numericScope) => void updateSettings({ numericScope })}
                    disabled={isExecuting}
                    fullWidth
                    size="sm"
                    ariaLabel="Numeric Subfolder Scope"
                  />
                </div>

                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3.5">
                  <div className="mb-2">
                    <div className="text-[13.5px] font-medium text-[var(--text-primary)]">
                      Collision Handling
                    </div>
                    <p className="text-[12px] text-[var(--text-tertiary)]">
                      Skip conflicting targets or append Windows-style suffixes like{" "}
                      <code className="font-mono text-[var(--text-secondary)]">(1)</code>
                    </p>
                  </div>
                  <SegmentedControl<CollisionHandling>
                    options={COLLISION_OPTIONS}
                    value={settings.collisionHandling}
                    onChange={(collisionHandling) =>
                      void updateSettings({ collisionHandling })
                    }
                    disabled={isExecuting}
                    fullWidth
                    size="sm"
                    ariaLabel="Collision Handling"
                  />
                </div>

                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3.5">
                  <div className="mb-2">
                    <div className="text-[13.5px] font-medium text-[var(--text-primary)]">
                      Random Suffix Case
                    </div>
                    <p className="text-[12px] text-[var(--text-tertiary)]">
                      Letter casing for Mode 1 Alphanumeric and Alphabetical suffixes
                    </p>
                  </div>
                  <SegmentedControl<RandomSuffixCase>
                    options={SUFFIX_CASE_OPTIONS}
                    value={settings.randomSuffixCase}
                    onChange={(randomSuffixCase) =>
                      void updateSettings({ randomSuffixCase })
                    }
                    disabled={isExecuting}
                    fullWidth
                    size="sm"
                    ariaLabel="Random Suffix Case"
                  />
                </div>
              </div>
            )}

            {/* Scanning */}
            {section === "scanning" && (
              <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3.5">
                <div className="flex items-center justify-between gap-4">
                  <div className="min-w-0">
                    <label
                      htmlFor="settings-include-hidden"
                      className="block cursor-pointer text-[13.5px] font-medium text-[var(--text-primary)]"
                    >
                      Include Hidden Files
                    </label>
                    <p className="mt-0.5 text-[12px] leading-relaxed text-[var(--text-tertiary)]">
                      Include files marked with the Windows Hidden attribute when scanning.
                      Protected OS system files and symbolic links are always skipped.
                    </p>
                  </div>
                  <OvalToggle
                    id="settings-include-hidden"
                    checked={settings.includeHiddenFiles}
                    onChange={(includeHiddenFiles) =>
                      void updateSettings({ includeHiddenFiles })
                    }
                    disabled={isExecuting}
                    label="Include Hidden Files"
                  />
                </div>
              </div>
            )}

            {/* About */}
            {section === "about" && (
              <div className="space-y-4">
                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-4">
                  <div className="flex items-baseline justify-between">
                    <h3 className="text-[16px] font-semibold tracking-[-0.02em] text-[var(--text-primary)]">
                      Renamify
                    </h3>
                    <span className="rounded-full bg-[var(--accent-soft)] px-2.5 py-0.5 font-mono text-[11.5px] font-medium text-[var(--accent)]">
                      v0.1.0
                    </span>
                  </div>
                  <p className="mt-2 text-[13px] leading-relaxed text-[var(--text-secondary)]">
                    Safe, fast bulk file renaming for Windows 10 and Windows 11. Powered by a
                    two-phase Rust execution engine with case-insensitive collision safety,
                    single-level Undo, and automatic crash recovery.
                  </p>
                </div>

                <div className="rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-4 text-[12.5px] text-[var(--text-secondary)]">
                  <div className="font-medium text-[var(--text-primary)]">
                    MIT License
                  </div>
                  <p className="mt-1 text-[var(--text-tertiary)]">
                    Copyright (c) 2026 Cong Tran
                  </p>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

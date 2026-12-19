import { useState } from "react";
import {
  CaretRight,
  FolderOpen,
  SpinnerGap,
  WarningCircle,
  X,
} from "@phosphor-icons/react";
import { useAppStore } from "../stores/useAppStore";
import {
  displayPath,
  FILE_CATEGORY_LABELS,
  FILE_CATEGORY_ORDER,
  splitPathBreadcrumbs,
} from "../types/ipc";
import { OvalToggle } from "./ui/primitives";

export function ScanFilterCard() {
  const activeFolder = useAppStore((s) => s.activeFolder);
  const includeSubfolders = useAppStore((s) => s.includeSubfolders);
  const scanResult = useAppStore((s) => s.scanResult);
  const isScanning = useAppStore((s) => s.isScanning);
  const scanError = useAppStore((s) => s.scanError);
  const selectedCategories = useAppStore((s) => s.selectedCategories);
  const isExecuting = useAppStore((s) => s.isExecuting);

  const chooseFolder = useAppStore((s) => s.chooseFolder);
  const setScanError = useAppStore((s) => s.setScanError);
  const setIncludeSubfolders = useAppStore((s) => s.setIncludeSubfolders);
  const toggleCategory = useAppStore((s) => s.toggleCategory);
  const selectAllCategories = useAppStore((s) => s.selectAllCategories);
  const clearAllCategories = useAppStore((s) => s.clearAllCategories);

  // True (default): show all 6 categories. False: hide categories with count 0.
  const [showAllCategories, setShowAllCategories] = useState(true);

  const breadcrumbs = activeFolder ? splitPathBreadcrumbs(activeFolder) : [];
  const fullDisplayPath = activeFolder ? displayPath(activeFolder) : "";
  const allSelected = selectedCategories.length === FILE_CATEGORY_ORDER.length;
  const noneSelected = selectedCategories.length === 0;
  const totalFiles = scanResult?.files.length ?? 0;
  const visibleCategories = showAllCategories
    ? FILE_CATEGORY_ORDER
    : FILE_CATEGORY_ORDER.filter(
        (category) => (scanResult?.categoryCounts[category] ?? 0) > 0,
      );

  return (
    <section className="px-3 pt-3 pb-1">
      <div className="mb-2 flex items-center justify-between">
        <h2 className="text-[13.5px] font-semibold tracking-[-0.01em] text-[var(--text-primary)]">
          Target Folder
        </h2>
      </div>

      {/* Compact Path Box + Icon-Only Folder Picker */}
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={() => void chooseFolder()}
          disabled={isExecuting || isScanning}
          title={fullDisplayPath || "Click to choose a folder or drag & drop one here"}
          className={`group flex h-[38px] min-w-0 flex-1 items-center gap-1 overflow-hidden rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] px-2.5 text-left transition-colors ${
            isExecuting || isScanning
              ? "cursor-not-allowed opacity-60"
              : "cursor-pointer hover:border-[var(--border-strong)]"
          }`}
        >
          {breadcrumbs.length > 0 ? (
            <div className="flex min-w-0 flex-1 items-center gap-0.5 overflow-hidden font-mono text-[12px] text-[var(--text-primary)]">
              {breadcrumbs.map((segment, index) => {
                const isLast = index === breadcrumbs.length - 1;
                return (
                  <span
                    key={`${segment}-${index}`}
                    className={`flex min-w-0 items-center gap-0.5 ${
                      isLast
                        ? "shrink-0 font-medium text-[var(--text-primary)]"
                        : "truncate text-[var(--text-secondary)]"
                    }`}
                  >
                    {index > 0 && (
                      <CaretRight
                        size={12}
                        weight="bold"
                        className="shrink-0 text-[var(--text-tertiary)]"
                      />
                    )}
                    <span className="truncate">{segment}</span>
                  </span>
                );
              })}
            </div>
          ) : (
            <span className="truncate text-[12.5px] text-[var(--text-tertiary)]">
              Drop a folder or browse…
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={() => void chooseFolder()}
          disabled={isExecuting || isScanning}
          aria-label="Choose Folder"
          title={activeFolder ? "Change Folder" : "Choose Folder"}
          className={`flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-control)] text-[var(--accent)] transition-colors ${
            isExecuting || isScanning
              ? "cursor-not-allowed opacity-50"
              : "cursor-pointer hover:bg-[var(--bg-control-hover)] active:bg-[var(--bg-control-active)]"
          }`}
        >
          {isScanning ? (
            <SpinnerGap size={17} className="animate-spin" />
          ) : (
            <FolderOpen size={17} weight="regular" />
          )}
        </button>
      </div>

      {/* Non-fatal scan or drag-drop error notice */}
      {scanError && (
        <div
          role="alert"
          className="mt-2.5 flex items-start gap-2 rounded-[8px] border border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] px-2.5 py-2 text-[12.5px] text-[var(--status-danger-fg)]"
        >
          <WarningCircle size={16} weight="fill" className="mt-0.5 shrink-0" />
          <span className="min-w-0 flex-1 leading-snug">{scanError}</span>
          <button
            type="button"
            onClick={() => setScanError(null)}
            aria-label="Dismiss error"
            className="shrink-0 cursor-pointer rounded p-0.5 opacity-75 hover:opacity-100"
          >
            <X size={14} />
          </button>
        </div>
      )}

      {/* Include Subfolders toggle */}
      <div className="mt-3.5 flex items-center justify-between gap-2">
        <label
          htmlFor="include-subfolders-toggle"
          className={`text-[13px] font-medium text-[var(--text-primary)] ${
            isExecuting ? "opacity-55" : "cursor-pointer"
          }`}
        >
          Include Subfolders
        </label>
        <OvalToggle
          id="include-subfolders-toggle"
          checked={includeSubfolders}
          onChange={setIncludeSubfolders}
          disabled={isExecuting || isScanning}
          label="Include Subfolders"
        />
      </div>

      {/* Shared Category Filters — default shows all 6; toggle hides count 0 */}
      <div className="mt-3">
        <div className="flex items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => setShowAllCategories((prev) => !prev)}
            aria-pressed={!showAllCategories}
            title={
              showAllCategories
                ? "Click to hide empty (0-count) categories"
                : "Click to show all 6 categories"
            }
            className="flex min-w-0 cursor-pointer items-center gap-1.5 rounded-[8px] py-0.5 pr-1 text-left transition-colors hover:text-[var(--text-primary)]"
          >
            <CaretRight
              size={13}
              weight="bold"
              className={`shrink-0 text-[var(--text-tertiary)] transition-transform duration-150 ${
                showAllCategories ? "rotate-90" : ""
              }`}
            />
            <span className="text-[11.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-tertiary)]">
              File Categories
            </span>
            {scanResult && (
              <span className="rounded-full bg-[var(--bg-inset)] px-2 py-[1px] font-mono text-[11px] text-[var(--text-secondary)]">
                {totalFiles} {totalFiles === 1 ? "file" : "files"}
              </span>
            )}
          </button>

          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              onClick={selectAllCategories}
              disabled={isExecuting || allSelected}
              className={`rounded-[8px] px-1.5 py-0.5 text-[12px] font-medium transition-colors ${
                isExecuting || allSelected
                  ? "cursor-not-allowed text-[var(--text-disabled)]"
                  : "cursor-pointer text-[var(--accent)] hover:bg-[var(--accent-soft)]"
              }`}
            >
              All
            </button>
            <span className="text-[11px] text-[var(--text-tertiary)]">/</span>
            <button
              type="button"
              onClick={clearAllCategories}
              disabled={isExecuting || noneSelected}
              className={`rounded-[8px] px-1.5 py-0.5 text-[12px] font-medium transition-colors ${
                isExecuting || noneSelected
                  ? "cursor-not-allowed text-[var(--text-disabled)]"
                  : "cursor-pointer text-[var(--text-secondary)] hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)]"
              }`}
            >
              None
            </button>
          </div>
        </div>

        <div className="mt-2">
          {visibleCategories.length === 0 ? (
            <p className="rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] px-2.5 py-2 text-[12px] text-[var(--text-tertiary)]">
              {!scanResult
                ? "Load a folder to view non-empty categories."
                : "No files found in this folder."}
            </p>
          ) : (
            <div className="grid grid-cols-2 gap-1.5">
              {visibleCategories.map((category) => {
                const isSelected = selectedCategories.includes(category);
                const count = scanResult?.categoryCounts[category] ?? 0;

                return (
                  <button
                    key={category}
                    type="button"
                    aria-pressed={isSelected}
                    disabled={isExecuting}
                    onClick={() => toggleCategory(category)}
                    className={`flex items-center justify-between gap-1.5 rounded-[8px] border px-2.5 py-1.5 text-[12.5px] font-medium transition-colors ${
                      isExecuting ? "cursor-not-allowed opacity-55" : "cursor-pointer"
                    } ${
                      isSelected
                        ? "border-[var(--accent-soft-border)] bg-[var(--accent-soft)] text-[var(--text-primary)]"
                        : "border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]"
                    }`}
                  >
                    <span className="truncate">{FILE_CATEGORY_LABELS[category]}</span>
                    <span
                      className={`font-mono text-[11.5px] ${
                        isSelected ? "text-[var(--accent)]" : "text-[var(--text-tertiary)]"
                      }`}
                    >
                      {count}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </section>
  );
}

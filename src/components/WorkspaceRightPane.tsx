import { useEffect, useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ArrowRight,
  FolderDashed,
  ListBullets,
  Trash,
  WarningCircle,
} from "@phosphor-icons/react";
import { useAppStore, type WorkspaceTab } from "../stores/useAppStore";
import {
  formatLogTime,
  formatPhaseLabel,
  formatValidationError,
  getRelativeSubdir,
  type LogTag,
  type PlannedItem,
} from "../types/ipc";
import { toggleWindowMaximize } from "../lib/window";
import { Card, SegmentedControl } from "./ui/primitives";
import { WindowControls } from "./WindowControls";

const PREVIEW_ROW_HEIGHT = 52;
const LOG_ROW_HEIGHT = 36;
const PREVIEW_GRID_CLASS =
  "grid grid-cols-[minmax(0,1fr)_22px_minmax(0,1fr)_132px] items-center gap-2 px-3";

function formatDisplayTag(tag: LogTag): string {
  return tag.replace(/^\[|\]$/g, "");
}

function getTagBadgeClass(tag: LogTag): string {
  switch (tag) {
    case "[RENAMED]":
      return "border-[var(--status-success-border)] bg-[var(--status-success-bg)] text-[var(--status-success-fg)]";
    case "[SKIPPED]":
      return "border-[var(--status-neutral-border)] bg-[var(--status-neutral-bg)] text-[var(--status-neutral-fg)]";
    case "[FAILED]":
      return "border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] text-[var(--status-danger-fg)]";
    case "[COMPLETED]":
      return "border-[var(--accent-soft-border)] bg-[var(--accent-soft)] text-[var(--accent)]";
    case "[UNDO]":
      return "border-[var(--status-info-border)] bg-[var(--status-info-bg)] text-[var(--status-info-fg)]";
  }
}

function getPreviewStatusBadge(item: PlannedItem): {
  label: string;
  title?: string;
  className: string;
} {
  if (item.status.kind === "pending") {
    if (item.collisionResolved) {
      return {
        label: "Auto-suffixed",
        title: "Collision automatically resolved with numeric suffix",
        className:
          "border-[var(--status-warning-border)] bg-[var(--status-warning-bg)] text-[var(--status-warning-fg)]",
      };
    }
    return {
      label: "Pending",
      className:
        "border-[var(--accent-soft-border)] bg-[var(--accent-soft)] text-[var(--accent)]",
    };
  }

  if (item.status.kind === "skipped") {
    if (item.status.reason === "noOp") {
      return {
        label: "Skipped: No-op",
        title: "Filename is unchanged",
        className:
          "border-[var(--status-neutral-border)] bg-[var(--status-neutral-bg)] text-[var(--status-neutral-fg)]",
      };
    }
    return {
      label: "Skipped: Collision",
      title: "Skipped due to a case-insensitive filename collision in this folder",
      className:
        "border-[var(--status-warning-border)] bg-[var(--status-warning-bg)] text-[var(--status-warning-fg)]",
    };
  }

  const reasonText = formatValidationError(item.status.reason);
  return {
    label: "Invalid",
    title: reasonText,
    className:
      "border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] text-[var(--status-danger-fg)]",
  };
}

export function WorkspaceRightPane() {
  const activeFolder = useAppStore((s) => s.activeFolder);
  const includeSubfolders = useAppStore((s) => s.includeSubfolders);
  const scanResult = useAppStore((s) => s.scanResult);
  const plan = useAppStore((s) => s.plan);
  const prefixError = useAppStore((s) => s.prefixError);
  const planError = useAppStore((s) => s.planError);
  const activeTab = useAppStore((s) => s.activeTab);
  const isExecuting = useAppStore((s) => s.isExecuting);
  const progress = useAppStore((s) => s.progress);
  const logs = useAppStore((s) => s.logs);
  const executionError = useAppStore((s) => s.executionError);

  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const clearLogs = useAppStore((s) => s.clearLogs);

  const previewScrollRef = useRef<HTMLDivElement>(null);
  const logScrollRef = useRef<HTMLDivElement>(null);

  const previewItems = plan?.items ?? [];

  const previewVirtualizer = useVirtualizer({
    count: previewItems.length,
    getScrollElement: () => previewScrollRef.current,
    estimateSize: () => PREVIEW_ROW_HEIGHT,
    overscan: 12,
  });

  const logVirtualizer = useVirtualizer({
    count: logs.length,
    getScrollElement: () => logScrollRef.current,
    estimateSize: () => LOG_ROW_HEIGHT,
    overscan: 16,
  });

  const prevIsExecutingRef = useRef(isExecuting);

  // Auto-scroll Activity Log to bottom while executing (if near bottom) and always on completion/cancellation.
  useEffect(() => {
    const justFinished = prevIsExecutingRef.current && !isExecuting;
    prevIsExecutingRef.current = isExecuting;

    if (activeTab !== "log" || logs.length === 0) {
      return;
    }

    if (justFinished) {
      const frame = window.requestAnimationFrame(() => {
        logVirtualizer.scrollToIndex(logs.length - 1, { align: "end" });
      });
      return () => window.cancelAnimationFrame(frame);
    }

    if (!isExecuting) {
      return;
    }

    const el = logScrollRef.current;
    if (!el) {
      return;
    }
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    if (distanceFromBottom < 160) {
      logVirtualizer.scrollToIndex(logs.length - 1, { align: "end" });
    }
    return undefined;
  }, [activeTab, logs.length, isExecuting, logVirtualizer]);

  const tabOptions = [
    { value: "preview" as const, label: "Preview", badge: previewItems.length },
    { value: "log" as const, label: "Activity Log", badge: logs.length },
  ];

  const skippedTotal =
    (plan?.skippedNoopCount ?? 0) + (plan?.skippedCollisionCount ?? 0);
  const invalidTotal = plan?.invalidCount ?? 0;

  const pct = progress?.percentage ?? 0;
  const processed = progress?.processed ?? 0;
  const total = progress?.total ?? 0;
  const phaseLabel = formatPhaseLabel(progress?.phase ?? null);

  return (
    <Card className="flex min-h-0 flex-1 flex-col overflow-hidden">
      {/* Unified Top Header Bar with Tabs, Draggable Spacer, Settings & Window Controls */}
      <div className="flex h-12 shrink-0 select-none items-center justify-between pl-3">
        <div className="flex min-w-0 items-center gap-2">
          <SegmentedControl<WorkspaceTab>
            options={tabOptions}
            value={activeTab}
            onChange={setActiveTab}
            size="xs"
            ariaLabel="Workspace View"
          />

          {activeTab === "preview" && plan && (
            <div className="flex items-center gap-1.5">
              <span className="inline-flex h-[30px] items-center rounded-[8px] border border-[var(--accent-soft-border)] bg-[var(--accent-soft)] px-2.5 font-mono text-[11px] font-medium leading-none text-[var(--accent)]">
                {plan.pendingCount} pending
              </span>
              {skippedTotal > 0 && (
                <span className="hidden h-[30px] items-center rounded-[8px] border border-[var(--status-neutral-border)] bg-[var(--status-neutral-bg)] px-2.5 font-mono text-[11px] leading-none text-[var(--status-neutral-fg)] xl:inline-flex">
                  {skippedTotal} skipped
                </span>
              )}
              {invalidTotal > 0 && (
                <span className="inline-flex h-[30px] items-center rounded-[8px] border border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] px-2.5 font-mono text-[11px] leading-none text-[var(--status-danger-fg)]">
                  {invalidTotal} invalid
                </span>
              )}
            </div>
          )}

          {activeTab === "log" && (
            <button
              type="button"
              onClick={clearLogs}
              disabled={isExecuting || logs.length === 0}
              className={`inline-flex h-[30px] shrink-0 items-center gap-1.5 rounded-[8px] border px-2.5 text-[11.5px] font-medium leading-none transition-colors ${
                isExecuting || logs.length === 0
                  ? "cursor-not-allowed border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-disabled)]"
                  : "cursor-pointer border-[var(--border-strong)] bg-[var(--bg-control)] text-[var(--text-secondary)] hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)]"
              }`}
            >
              <Trash size={14} />
              <span>Clear Log</span>
            </button>
          )}
        </div>

        {/* Flexible draggable spacer */}
        <div
          data-tauri-drag-region
          onDoubleClick={toggleWindowMaximize}
          className="h-full min-w-3 flex-1"
        />

        {/* Integrated Settings & Windows controls */}
        <WindowControls />
      </div>

      {/* Non-fatal execution or planning error banner */}
      {(executionError || planError) && (
        <div
          role="alert"
          className="mx-3 mb-2 flex shrink-0 items-center gap-2 rounded-[8px] border border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] px-3 py-2 text-[12.5px] text-[var(--status-danger-fg)]"
        >
          <WarningCircle size={16} weight="fill" className="shrink-0" />
          <span className="truncate" title={executionError ?? planError ?? undefined}>
            {executionError ?? planError}
          </span>
        </div>
      )}

      {/* Main Virtualized Body framed inside a distinct rounded inner surface */}
      <div className="mx-3 flex min-h-0 flex-1 flex-col overflow-hidden rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-layer)]">
        {activeTab === "preview" ? (
          <div className="flex min-h-0 flex-1 flex-col">
            {previewItems.length === 0 ? (
            <div className="flex flex-1 flex-col items-center justify-center p-6 text-center">
              <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-tertiary)]">
                <FolderDashed size={26} weight="regular" />
              </div>
              {!activeFolder ? (
                <>
                  <p className="text-[14px] font-semibold text-[var(--text-primary)]">
                    No Folder Selected
                  </p>
                  <p className="mt-1 max-w-xs text-[13px] text-[var(--text-secondary)]">
                    Choose a target folder from the left panel or drag and drop a folder
                    anywhere onto this window to preview renames.
                  </p>
                </>
              ) : prefixError ? (
                <>
                  <p className="text-[14px] font-semibold text-[var(--status-danger-fg)]">
                    Invalid Prefix
                  </p>
                  <p className="mt-1 max-w-sm text-[13px] text-[var(--text-secondary)]">
                    {prefixError}
                  </p>
                </>
              ) : (scanResult?.files.length ?? 0) === 0 ? (
                <>
                  <p className="text-[14px] font-semibold text-[var(--text-primary)]">
                    Folder Is Empty
                  </p>
                  <p className="mt-1 max-w-xs text-[13px] text-[var(--text-secondary)]">
                    No eligible files were found in this folder. Try enabling Include
                    Subfolders or Include Hidden Files in Settings.
                  </p>
                </>
              ) : (
                <>
                  <p className="text-[14px] font-semibold text-[var(--text-primary)]">
                    No Matching Files
                  </p>
                  <p className="mt-1 max-w-xs text-[13px] text-[var(--text-secondary)]">
                    All {scanResult?.files.length ?? 0} files are currently excluded by the
                    selected category filters.
                  </p>
                </>
              )}
            </div>
          ) : (
            <div
              ref={previewScrollRef}
              className="min-h-0 flex-1 overflow-y-auto"
            >
              {/* Sticky header inside the exact same scroll container for pixel-perfect alignment */}
              <div
                className={`${PREVIEW_GRID_CLASS} sticky top-0 z-10 bg-[var(--bg-layer)] py-2 text-[11px] font-semibold uppercase tracking-[0.04em] text-[var(--text-tertiary)]`}
              >
                <span>Original Name</span>
                <span aria-hidden="true" />
                <span>Target Name</span>
                <span className="text-right">Status</span>
              </div>

              <div
                style={{
                  height: `${previewVirtualizer.getTotalSize()}px`,
                  position: "relative",
                  width: "100%",
                }}
              >
                {previewVirtualizer.getVirtualItems().map((virtualRow) => {
                  const item = previewItems[virtualRow.index];
                  const badge = getPreviewStatusBadge(item);
                  const relSubdir =
                    includeSubfolders && activeFolder
                      ? getRelativeSubdir(activeFolder, item.parentDir)
                      : "";
                  const invalidReason =
                    item.status.kind === "invalid"
                      ? formatValidationError(item.status.reason)
                      : null;

                  return (
                    <div
                      key={virtualRow.key}
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        width: "100%",
                        height: `${PREVIEW_ROW_HEIGHT}px`,
                        transform: `translateY(${virtualRow.start}px)`,
                      }}
                      className={`${PREVIEW_GRID_CLASS} transition-colors hover:bg-[var(--bg-row-hover)] ${
                        virtualRow.index < previewItems.length - 1
                          ? "border-b border-[var(--border-subtle)]"
                          : ""
                      }`}
                    >
                      {/* Original Name + optional relative subfolder */}
                      <div className="min-w-0">
                        <div
                          className="truncate font-mono text-[13px] text-[var(--text-primary)]"
                          title={item.originalName}
                        >
                          {item.originalName}
                        </div>
                        {relSubdir && (
                          <div
                            className="truncate font-mono text-[11px] text-[var(--text-tertiary)]"
                            title={relSubdir}
                          >
                            {relSubdir}\
                          </div>
                        )}
                      </div>

                      <div className="flex items-center justify-center text-[var(--text-tertiary)]">
                        <ArrowRight size={15} weight="bold" />
                      </div>

                      {/* Target Name + optional invalid reason */}
                      <div className="min-w-0">
                        <div
                          className={`truncate font-mono text-[13px] ${
                            item.status.kind === "pending"
                              ? "font-medium text-[var(--text-primary)]"
                              : item.status.kind === "invalid"
                                ? "text-[var(--status-danger-fg)]"
                                : "text-[var(--text-tertiary)]"
                          }`}
                          title={item.targetName}
                        >
                          {item.targetName}
                        </div>
                        {invalidReason && (
                          <div
                            className="truncate text-[11px] text-[var(--status-danger-fg)]"
                            title={invalidReason}
                          >
                            {invalidReason}
                          </div>
                        )}
                      </div>

                      {/* Status badge */}
                      <div className="flex justify-end">
                        <span
                          title={badge.title}
                          className={`inline-flex max-w-full truncate rounded-[8px] border px-2 py-0.5 text-[11.5px] font-medium ${badge.className}`}
                        >
                          {badge.label}
                        </span>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      ) : (
        /* Activity Log Tab */
        <div className="flex min-h-0 flex-1 flex-col">
          {logs.length === 0 ? (
            <div className="flex flex-1 flex-col items-center justify-center p-6 text-center">
              <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-[12px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-tertiary)]">
                <ListBullets size={26} weight="regular" />
              </div>
              <p className="text-[14px] font-semibold text-[var(--text-primary)]">
                Activity Log Is Empty
              </p>
              <p className="mt-1 max-w-xs text-[13px] text-[var(--text-secondary)]">
                Execution and undo events will stream here in real time once you start
                processing a batch.
              </p>
            </div>
          ) : (
            <div
              ref={logScrollRef}
              className="min-h-0 flex-1 overflow-y-auto"
            >
              <div
                style={{
                  height: `${logVirtualizer.getTotalSize()}px`,
                  position: "relative",
                  width: "100%",
                }}
              >
                {logVirtualizer.getVirtualItems().map((virtualRow) => {
                  const entry = logs[virtualRow.index];
                  const timeStr = formatLogTime(entry.timestamp);

                  return (
                    <div
                      key={virtualRow.key}
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        width: "100%",
                        height: `${LOG_ROW_HEIGHT}px`,
                        transform: `translateY(${virtualRow.start}px)`,
                      }}
                      className={`flex items-center gap-2.5 px-3 font-mono text-[12.5px] hover:bg-[var(--bg-row-hover)] ${
                        virtualRow.index < logs.length - 1
                          ? "border-b border-[var(--border-subtle)]"
                          : ""
                      }`}
                    >
                      <span className="shrink-0 text-[11.5px] text-[var(--text-tertiary)]">
                        {timeStr}
                      </span>
                      <span
                        className={`shrink-0 rounded-[8px] border px-2 py-[1px] text-[10.5px] font-semibold leading-tight ${getTagBadgeClass(
                          entry.tag,
                        )}`}
                      >
                        {formatDisplayTag(entry.tag)}
                      </span>
                      <span
                        className="min-w-0 flex-1 truncate text-[var(--text-primary)]"
                        title={entry.message}
                      >
                        {entry.message}
                      </span>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}

      </div>

      {/* Anchored Linear Progress Bar Footer */}
      <div className="shrink-0 bg-[var(--bg-card)] p-3">
        <div className="mb-1.5 flex items-center justify-between text-[12px]">
          <span className="font-medium text-[var(--text-secondary)]">
            {phaseLabel}
          </span>
          <div className="flex items-center gap-2.5 font-mono text-[12px] text-[var(--text-secondary)]">
            <span>
              {processed}/{total}
            </span>
            <span className="w-9 text-right font-semibold text-[var(--text-primary)]">
              {pct}%
            </span>
          </div>
        </div>

        <div
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={pct}
          aria-label="Batch rename progress"
          className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-segment-track)]"
        >
          <div
            className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-150 ease-out"
            style={{ width: `${Math.min(100, Math.max(0, pct))}%` }}
          />
        </div>
      </div>
    </Card>
  );
}

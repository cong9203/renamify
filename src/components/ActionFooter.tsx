import { ArrowCounterClockwise, Play, StopCircle } from "@phosphor-icons/react";
import { useAppStore } from "../stores/useAppStore";

export function ActionFooter() {
  const activeFolder = useAppStore((s) => s.activeFolder);
  const plan = useAppStore((s) => s.plan);
  const prefixError = useAppStore((s) => s.prefixError);
  const isScanning = useAppStore((s) => s.isScanning);
  const isPlanning = useAppStore((s) => s.isPlanning);
  const isExecuting = useAppStore((s) => s.isExecuting);
  const isCancelling = useAppStore((s) => s.isCancelling);
  const activeOperationKind = useAppStore((s) => s.activeOperationKind);
  const undoAvailability = useAppStore((s) => s.undoAvailability);

  const startProcessing = useAppStore((s) => s.startProcessing);
  const requestCancel = useAppStore((s) => s.requestCancel);
  const runUndoLastBatch = useAppStore((s) => s.runUndoLastBatch);

  const pendingCount = plan?.pendingCount ?? 0;
  const canStart =
    !isExecuting &&
    !isScanning &&
    !isPlanning &&
    Boolean(activeFolder) &&
    prefixError === null &&
    pendingCount > 0;

  const canUndo = !isExecuting && undoAvailability.available;
  const canCancel = isExecuting && activeOperationKind !== "recovery" && !isCancelling;

  const undoLabel = undoAvailability.available
    ? `Undo Last Batch (${undoAvailability.fileCount} ${undoAvailability.fileCount === 1 ? "file" : "files"})`
    : "Undo Last Batch — no completed batch available";

  return (
    <div className="mt-auto shrink-0 px-3 pb-3 pt-2">
      <div className="flex items-center gap-2">
        {isExecuting ? (
          <button
            type="button"
            onClick={() => void requestCancel()}
            disabled={!canCancel}
            className={`flex h-10 flex-1 items-center justify-center gap-2 rounded-[8px] border border-[var(--status-danger-border)] bg-[var(--status-danger-fg)] px-3 text-[13.5px] font-semibold text-white transition-opacity ${
              canCancel ? "cursor-pointer hover:opacity-90 active:opacity-85" : "cursor-not-allowed opacity-60"
            }`}
          >
            <StopCircle size={18} weight="fill" />
            <span>{isCancelling ? "Cancelling…" : "Cancel"}</span>
          </button>
        ) : (
          <button
            type="button"
            onClick={() => void startProcessing()}
            disabled={!canStart}
            className={`flex h-10 flex-1 items-center justify-center gap-2 rounded-[8px] px-3 text-[13.5px] font-semibold transition-colors ${
              canStart
                ? "cursor-pointer bg-[var(--accent)] text-[var(--accent-fg)] hover:bg-[var(--accent-hover)]"
                : "cursor-not-allowed bg-[var(--bg-control-active)] text-[var(--text-disabled)]"
            }`}
          >
            <Play size={17} weight="fill" />
            <span>
              Start Processing
              {pendingCount > 0 ? ` (${pendingCount})` : ""}
            </span>
          </button>
        )}

        <button
          type="button"
          onClick={() => void runUndoLastBatch()}
          disabled={!canUndo}
          aria-label={undoLabel}
          title={undoLabel}
          className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-[8px] border transition-colors ${
            canUndo
              ? "cursor-pointer border-[var(--border-strong)] bg-[var(--bg-control)] text-[var(--text-primary)] hover:bg-[var(--bg-control-hover)] active:bg-[var(--bg-control-active)]"
              : "cursor-not-allowed border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-disabled)]"
          }`}
        >
          <ArrowCounterClockwise size={18} weight="regular" />
        </button>
      </div>
    </div>
  );
}

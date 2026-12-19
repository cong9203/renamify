import {
  ArrowCounterClockwise,
  CheckCircle,
  SpinnerGap,
  Warning,
  WarningCircle,
} from "@phosphor-icons/react";
import { useAppStore } from "../stores/useAppStore";
import { extractBaseName, formatLocalDateTime } from "../types/ipc";

/**
 * Strictly blocking startup Crash Recovery dialog.
 * Does NOT dismiss on backdrop click or Escape while unresolved — requires explicit
 * `Restore Files` or `Dismiss` user action.
 */
export function CrashRecoveryDialog() {
  const recoveryStatus = useAppStore((s) => s.recoveryStatus);
  const recoveryReport = useAppStore((s) => s.recoveryReport);
  const recoveryError = useAppStore((s) => s.recoveryError);
  const isRecovering = useAppStore((s) => s.isRecovering);

  const restoreInterruptedBatch = useAppStore((s) => s.restoreInterruptedBatch);
  const dismissRecovery = useAppStore((s) => s.dismissRecovery);
  const closeRecoveryReport = useAppStore((s) => s.closeRecoveryReport);

  const hasUnresolvedRecovery = Boolean(
    recoveryStatus &&
      (recoveryStatus.hasPendingRecovery || recoveryStatus.journalCorrupted),
  );

  if (!hasUnresolvedRecovery && !recoveryReport) {
    return null;
  }

  return (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="crash-recovery-title"
      className="modal-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
    >
      <div className="w-full max-w-[480px] overflow-hidden rounded-[16px] border border-[var(--border-strong)] bg-[var(--bg-card)] shadow-[var(--shadow-modal)]">
        {/* Recovery Result Report View */}
        {recoveryReport ? (
          <div className="p-5">
            <div className="flex items-start gap-3">
              <div
                className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] border ${
                  recoveryReport.failedItems.length > 0
                    ? "border-[var(--status-warning-border)] bg-[var(--status-warning-bg)] text-[var(--status-warning-fg)]"
                    : "border-[var(--status-success-border)] bg-[var(--status-success-bg)] text-[var(--status-success-fg)]"
                }`}
              >
                {recoveryReport.failedItems.length > 0 ? (
                  <Warning size={22} weight="fill" />
                ) : (
                  <CheckCircle size={22} weight="fill" />
                )}
              </div>

              <div className="min-w-0 flex-1">
                <h2
                  id="crash-recovery-title"
                  className="text-[15px] font-semibold text-[var(--text-primary)]"
                >
                  Recovery Complete
                </h2>
                <p className="mt-1 text-[13px] leading-relaxed text-[var(--text-secondary)]">
                  Restored{" "}
                  <span className="font-mono font-semibold text-[var(--text-primary)]">
                    {recoveryReport.restoredCount}
                  </span>{" "}
                  {recoveryReport.restoredCount === 1 ? "file" : "files"}
                  {recoveryReport.alreadyResolvedCount > 0 && (
                    <>
                      {" "}
                      (
                      <span className="font-mono">
                        {recoveryReport.alreadyResolvedCount}
                      </span>{" "}
                      already resolved)
                    </>
                  )}
                  .
                </p>
              </div>
            </div>

            {recoveryReport.failedItems.length > 0 && (
              <div className="mt-3.5 max-h-40 overflow-y-auto rounded-[10px] border border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] p-2.5">
                <div className="mb-1.5 text-[11px] font-semibold text-[var(--status-danger-fg)]">
                  {recoveryReport.failedItems.length}{" "}
                  {recoveryReport.failedItems.length === 1
                    ? "item could not be restored:"
                    : "items could not be restored:"}
                </div>
                <ul className="space-y-1 font-mono text-[11px] text-[var(--status-danger-fg)]">
                  {recoveryReport.failedItems.map((fail, idx) => (
                    <li
                      key={`${fail.originalPath}-${idx}`}
                      className="truncate"
                      title={`${extractBaseName(fail.originalPath)}: ${fail.reason}`}
                    >
                      {extractBaseName(fail.originalPath)} — {fail.reason}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div className="mt-5 flex justify-end gap-2">
              {!recoveryReport.journalCleaned && (
                <button
                  type="button"
                  disabled={isRecovering}
                  onClick={() => void dismissRecovery()}
                  className="h-8 cursor-pointer rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-control)] px-3 text-[12px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)]"
                >
                  Dismiss Journal
                </button>
              )}
              <button
                type="button"
                onClick={closeRecoveryReport}
                className="h-8 cursor-pointer rounded-[8px] bg-[var(--accent)] px-4 text-[12px] font-semibold text-[var(--accent-fg)] hover:bg-[var(--accent-hover)]"
              >
                Close
              </button>
            </div>
          </div>
        ) : (
          /* Pending or Corrupted Recovery Prompt View */
          <div className="p-5">
            <div className="flex items-start gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] border border-[var(--status-warning-border)] bg-[var(--status-warning-bg)] text-[var(--status-warning-fg)]">
                <Warning size={22} weight="fill" />
              </div>

              <div className="min-w-0 flex-1">
                <h2
                  id="crash-recovery-title"
                  className="text-[15px] font-semibold text-[var(--text-primary)]"
                >
                  {recoveryStatus?.journalCorrupted
                    ? "Corrupted Recovery Journal Detected"
                    : "Interrupted Rename Batch Detected"}
                </h2>
                <p className="mt-1 text-[13px] leading-relaxed text-[var(--text-secondary)]">
                  {recoveryStatus?.journalCorrupted
                    ? "A previous crash recovery journal file could not be read. You can safely dismiss it to continue."
                    : "Renamify detected an interrupted operation from a previous session. You can restore the affected files back to their original names."}
                </p>
              </div>
            </div>

            {recoveryStatus && !recoveryStatus.journalCorrupted && (
              <div className="mt-3.5 rounded-[10px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] p-3">
                <div className="flex items-center justify-between text-[11.5px]">
                  <span className="text-[var(--text-tertiary)]">Recorded</span>
                  <span className="font-mono text-[var(--text-primary)]">
                    {formatLocalDateTime(recoveryStatus.createdAt)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11.5px]">
                  <span className="text-[var(--text-tertiary)]">
                    Files Pending Restoration
                  </span>
                  <span className="font-mono font-semibold text-[var(--text-primary)]">
                    {recoveryStatus.remainingTempFiles.length} /{" "}
                    {recoveryStatus.totalEntries}
                  </span>
                </div>

                {recoveryStatus.remainingTempFiles.length > 0 && (
                  <div className="mt-2.5 max-h-32 overflow-y-auto border-t border-[var(--border-subtle)] pt-2">
                    <ul className="space-y-1 font-mono text-[11px] text-[var(--text-secondary)]">
                      {recoveryStatus.remainingTempFiles.slice(0, 50).map((entry, idx) => {
                        const originalFileName = extractBaseName(entry.originalPath);
                        return (
                          <li
                            key={`${entry.originalPath}-${idx}`}
                            className="truncate"
                            title={originalFileName}
                          >
                            {originalFileName}
                          </li>
                        );
                      })}
                      {recoveryStatus.remainingTempFiles.length > 50 && (
                        <li className="text-[var(--text-tertiary)]">
                          +{recoveryStatus.remainingTempFiles.length - 50} more files…
                        </li>
                      )}
                    </ul>
                  </div>
                )}
              </div>
            )}

            {recoveryError && (
              <div
                role="alert"
                className="mt-3 flex items-start gap-2 rounded-[8px] border border-[var(--status-danger-border)] bg-[var(--status-danger-bg)] px-3 py-2 text-[11.5px] text-[var(--status-danger-fg)]"
              >
                <WarningCircle size={14} weight="fill" className="mt-0.5 shrink-0" />
                <span className="min-w-0 flex-1">{recoveryError}</span>
              </div>
            )}

            <div className="mt-5 flex items-center justify-end gap-2">
              <button
                type="button"
                disabled={isRecovering}
                onClick={() => void dismissRecovery()}
                className={`h-8 rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-control)] px-3 text-[12px] font-medium text-[var(--text-secondary)] transition-colors ${
                  isRecovering
                    ? "cursor-not-allowed opacity-50"
                    : "cursor-pointer hover:bg-[var(--bg-control-hover)] hover:text-[var(--text-primary)]"
                }`}
              >
                Dismiss
              </button>

              {!recoveryStatus?.journalCorrupted && (
                <button
                  type="button"
                  disabled={isRecovering}
                  onClick={() => void restoreInterruptedBatch()}
                  className={`inline-flex h-8 items-center gap-1.5 rounded-[8px] bg-[var(--accent)] px-3.5 text-[12px] font-semibold text-[var(--accent-fg)] transition-colors ${
                    isRecovering
                      ? "cursor-not-allowed opacity-60"
                      : "cursor-pointer hover:bg-[var(--accent-hover)]"
                  }`}
                >
                  {isRecovering ? (
                    <SpinnerGap size={16} className="animate-spin" />
                  ) : (
                    <ArrowCounterClockwise size={16} weight="bold" />
                  )}
                  <span>{isRecovering ? "Restoring…" : "Restore Files"}</span>
                </button>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

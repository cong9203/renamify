import { Channel, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  ActivityLogEntry,
  AppSettings,
  ExecutionEvent,
  ExecutionProgress,
  ExecutionSummary,
  PreviewPlanRequest,
  RecoveryReport,
  RecoveryStatus,
  RenamePlan,
  ScanOptions,
  ScanResult,
  UndoAvailability,
} from "../types/ipc";

export async function pickFolder(defaultPath?: string): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Select Target Folder",
    defaultPath: defaultPath || undefined,
  });

  if (typeof selected === "string" && selected.trim().length > 0) {
    return selected;
  }
  return null;
}

export async function scanDirectory(options: ScanOptions): Promise<ScanResult> {
  return invoke<ScanResult>("scan_directory", { options });
}

export async function previewPlan(
  request: PreviewPlanRequest,
): Promise<RenamePlan> {
  return invoke<RenamePlan>("preview_plan", { request });
}

export async function startRename(
  plan: RenamePlan,
  onEvent: (event: ExecutionEvent) => void,
): Promise<ExecutionSummary> {
  const channel = new Channel<ExecutionEvent>();
  channel.onmessage = onEvent;
  return invoke<ExecutionSummary>("start_rename", {
    plan,
    onEvent: channel,
  });
}

export async function cancelOperation(): Promise<boolean> {
  return invoke<boolean>("cancel_operation");
}

export async function undoLastBatch(
  onEvent: (event: ExecutionEvent) => void,
): Promise<ExecutionSummary> {
  const channel = new Channel<ExecutionEvent>();
  channel.onmessage = onEvent;
  return invoke<ExecutionSummary>("undo_last_batch", {
    onEvent: channel,
  });
}

export async function getUndoAvailability(): Promise<UndoAvailability> {
  return invoke<UndoAvailability>("get_undo_availability");
}

export async function checkRecoveryJournal(): Promise<RecoveryStatus> {
  return invoke<RecoveryStatus>("check_recovery_journal");
}

export async function recoverInterruptedBatch(): Promise<RecoveryReport> {
  return invoke<RecoveryReport>("recover_interrupted_batch");
}

export async function dismissRecoveryJournal(): Promise<void> {
  return invoke<void>("dismiss_recovery_journal");
}

export async function loadSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("load_settings");
}

export async function saveSettings(settings: AppSettings): Promise<void> {
  return invoke<void>("save_settings", { settings });
}

export interface RafBatchFlush {
  progress: ExecutionProgress | null;
  logs: ActivityLogEntry[];
}

export interface RafEventBatcher {
  push: (event: ExecutionEvent) => void;
  flushNow: () => void;
  dispose: () => void;
}

/**
 * Buffers high-volume `Channel<ExecutionEvent>` payloads into a mutable queue and flushes
 * at most once per animation frame (`requestAnimationFrame`), plus synchronously on settlement.
 */
export function createRafEventBatcher(
  onFlush: (batch: RafBatchFlush) => void,
): RafEventBatcher {
  let latestProgress: ExecutionProgress | null = null;
  let pendingLogs: ActivityLogEntry[] = [];
  let frameId: number | null = null;

  const flush = () => {
    frameId = null;
    if (latestProgress === null && pendingLogs.length === 0) {
      return;
    }
    const progressToEmit = latestProgress;
    const logsToEmit = pendingLogs;
    latestProgress = null;
    pendingLogs = [];
    onFlush({ progress: progressToEmit, logs: logsToEmit });
  };

  const scheduleFlush = () => {
    if (frameId !== null) {
      return;
    }
    if (typeof window !== "undefined" && typeof window.requestAnimationFrame === "function") {
      frameId = window.requestAnimationFrame(flush);
    } else {
      flush();
    }
  };

  return {
    push(event: ExecutionEvent) {
      if (event.event === "progress") {
        latestProgress = event.data;
      } else if (event.event === "log") {
        pendingLogs.push(event.data);
      }
      scheduleFlush();
    },
    flushNow() {
      if (frameId !== null && typeof window !== "undefined") {
        window.cancelAnimationFrame(frameId);
      }
      flush();
    },
    dispose() {
      if (frameId !== null && typeof window !== "undefined") {
        window.cancelAnimationFrame(frameId);
      }
      frameId = null;
      latestProgress = null;
      pendingLogs = [];
    },
  };
}

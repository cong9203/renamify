import { create } from "zustand";
import {
  cancelOperation,
  checkRecoveryJournal,
  createRafEventBatcher,
  dismissRecoveryJournal,
  getUndoAvailability,
  loadSettings,
  pickFolder,
  previewPlan,
  recoverInterruptedBatch,
  saveSettings,
  scanDirectory,
  startRename,
  undoLastBatch,
} from "../lib/ipc";
import {
  DEFAULT_APP_SETTINGS,
  EMPTY_UNDO_AVAILABILITY,
  FILE_CATEGORY_ORDER,
  parseIpcError,
  type ActivityLogEntry,
  type AppSettings,
  type CaseStyle,
  type ExecutionProgress,
  type ExecutionSummary,
  type FileCategory,
  type FileFilter,
  type PlannerSettings,
  type RandomizeStrategyKind,
  type RecoveryReport,
  type RecoveryStatus,
  type RenameMode,
  type RenameModeKind,
  type RenamePlan,
  type ScanResult,
  type UndoAvailability,
} from "../types/ipc";

function generateRandomSeed(): number {
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    const buf = new Uint32Array(2);
    crypto.getRandomValues(buf);
    // Construct a positive integer within JS safe integer range [1, 2^53 - 1]
    const hi = buf[0] & 0x1fffff;
    const lo = buf[1];
    const combined = hi * 0x100000000 + lo;
    return combined > 0 ? combined : 1;
  }
  return Math.max(1, Math.floor(Math.random() * Number.MAX_SAFE_INTEGER));
}

function clampRandomLength(length: number): number {
  if (!Number.isFinite(length)) {
    return 4;
  }
  return Math.min(5, Math.max(2, Math.round(length)));
}

function toPlannerSettings(settings: AppSettings): PlannerSettings {
  return {
    numericScope: settings.numericScope,
    collisionHandling: settings.collisionHandling,
    randomSuffixCase: settings.randomSuffixCase,
  };
}

function buildFileFilter(selectedCategories: FileCategory[]): FileFilter {
  if (selectedCategories.length === 0) {
    return {
      categories: { kind: "none" },
      extensions: { kind: "all" },
    };
  }
  if (selectedCategories.length === FILE_CATEGORY_ORDER.length) {
    return {
      categories: { kind: "all" },
      extensions: { kind: "all" },
    };
  }
  return {
    categories: { kind: "only", values: selectedCategories },
    extensions: { kind: "all" },
  };
}

function buildRenameMode(state: {
  activeMode: RenameModeKind;
  prefix: string;
  randomizeStrategyKind: RandomizeStrategyKind;
  randomLength: number;
  seed: number;
  normalizeSpaces: boolean;
  caseStyle: CaseStyle;
}): RenameMode {
  switch (state.activeMode) {
    case "randomize": {
      const strategy =
        state.randomizeStrategyKind === "numericOnly"
          ? ({ kind: "numericOnly" } as const)
          : state.randomizeStrategyKind === "alphanumeric"
            ? ({ kind: "alphanumeric", length: clampRandomLength(state.randomLength) } as const)
            : ({ kind: "alphabetical", length: clampRandomLength(state.randomLength) } as const);
      return {
        mode: "randomize",
        prefix: state.prefix,
        strategy,
        seed: state.seed,
      };
    }
    case "cleanDots":
      return {
        mode: "cleanDots",
        normalizeSpaces: state.normalizeSpaces,
      };
    case "caseConvert":
      return {
        mode: "caseConvert",
        style: state.caseStyle,
      };
  }
}

// Module-level sequencing guards to keep async IPC race-free without polluting Zustand snapshots.
let scanRequestSeq = 0;
let previewRequestSeq = 0;
let previewDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let settingsSaveQueue: Promise<void> = Promise.resolve();
let initialized = false;

export type WorkspaceTab = "preview" | "log";
export type ActiveOperationKind = "rename" | "undo" | "recovery" | null;

interface AppStoreState {
  // Settings
  settings: AppSettings;
  settingsLoaded: boolean;
  settingsError: string | null;
  isSettingsOpen: boolean;

  // Folder scan & shared filters
  activeFolder: string | null;
  includeSubfolders: boolean;
  scanResult: ScanResult | null;
  isScanning: boolean;
  scanError: string | null;
  selectedCategories: FileCategory[];

  // Active mode & options
  activeMode: RenameModeKind;
  prefix: string;
  randomizeStrategyKind: RandomizeStrategyKind;
  randomLength: number;
  seed: number;
  normalizeSpaces: boolean;
  caseStyle: CaseStyle;
  prefixError: string | null;

  // Preview plan
  plan: RenamePlan | null;
  isPlanning: boolean;
  planError: string | null;

  // Execution, progress, logs & undo
  activeTab: WorkspaceTab;
  isExecuting: boolean;
  isCancelling: boolean;
  activeOperationKind: ActiveOperationKind;
  progress: ExecutionProgress | null;
  logs: ActivityLogEntry[];
  lastSummary: ExecutionSummary | null;
  executionError: string | null;
  undoAvailability: UndoAvailability;

  // Startup Crash Recovery
  recoveryStatus: RecoveryStatus | null;
  recoveryReport: RecoveryReport | null;
  recoveryError: string | null;
  isRecovering: boolean;

  // Lifecycle & Settings actions
  initializeApp: () => Promise<void>;
  setSettingsOpen: (open: boolean) => void;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  clearSettingsError: () => void;

  // Folder & Filter actions
  chooseFolder: () => Promise<void>;
  loadFolder: (folderPath: string, options?: { preserveExecutionState?: boolean }) => Promise<void>;
  setScanError: (message: string | null) => void;
  setIncludeSubfolders: (include: boolean) => void;
  toggleCategory: (category: FileCategory) => void;
  selectAllCategories: () => void;
  clearAllCategories: () => void;

  // Mode & Preview actions
  setActiveMode: (mode: RenameModeKind) => void;
  setPrefix: (prefix: string) => void;
  setRandomizeStrategyKind: (kind: RandomizeStrategyKind) => void;
  setRandomLength: (length: number) => void;
  reshuffle: () => void;
  setNormalizeSpaces: (normalize: boolean) => void;
  setCaseStyle: (style: CaseStyle) => void;
  recalculatePreview: (options?: { debounceMs?: number }) => void;

  // Workspace & Execution actions
  setActiveTab: (tab: WorkspaceTab) => void;
  clearLogs: () => void;
  startProcessing: () => Promise<void>;
  requestCancel: () => Promise<void>;
  runUndoLastBatch: () => Promise<void>;

  // Recovery actions
  restoreInterruptedBatch: () => Promise<void>;
  dismissRecovery: () => Promise<void>;
  closeRecoveryReport: () => void;
}

export const useAppStore = create<AppStoreState>((set, get) => ({
  // Initial state
  settings: { ...DEFAULT_APP_SETTINGS },
  settingsLoaded: false,
  settingsError: null,
  isSettingsOpen: false,

  activeFolder: null,
  includeSubfolders: false,
  scanResult: null,
  isScanning: false,
  scanError: null,
  selectedCategories: [...FILE_CATEGORY_ORDER],

  activeMode: "randomize",
  prefix: "",
  randomizeStrategyKind: "numericOnly",
  randomLength: 4,
  seed: generateRandomSeed(),
  normalizeSpaces: true,
  caseStyle: "sentenceCase",
  prefixError: null,

  plan: null,
  isPlanning: false,
  planError: null,

  activeTab: "preview",
  isExecuting: false,
  isCancelling: false,
  activeOperationKind: null,
  progress: null,
  logs: [],
  lastSummary: null,
  executionError: null,
  undoAvailability: { ...EMPTY_UNDO_AVAILABILITY },

  recoveryStatus: null,
  recoveryReport: null,
  recoveryError: null,
  isRecovering: false,

  initializeApp: async () => {
    if (initialized) {
      return;
    }
    initialized = true;

    try {
      const loaded = await loadSettings();
      set({ settings: loaded, settingsLoaded: true, settingsError: null });
    } catch (err) {
      const parsed = parseIpcError(err);
      set({
        settings: { ...DEFAULT_APP_SETTINGS },
        settingsLoaded: true,
        settingsError: parsed.message,
      });
    }

    try {
      const undo = await getUndoAvailability();
      set({ undoAvailability: undo });
    } catch {
      set({ undoAvailability: { ...EMPTY_UNDO_AVAILABILITY } });
    }

    try {
      const recovery = await checkRecoveryJournal();
      if (recovery.hasPendingRecovery || recovery.journalCorrupted) {
        set({ recoveryStatus: recovery, recoveryError: null });
      } else {
        set({ recoveryStatus: null, recoveryError: null });
      }
    } catch (err) {
      const parsed = parseIpcError(err);
      set({ recoveryError: parsed.message });
    }
  },

  setSettingsOpen: (open) => {
    if (open && get().isExecuting) {
      return;
    }
    set({ isSettingsOpen: open, settingsError: open ? null : get().settingsError });
  },

  clearSettingsError: () => set({ settingsError: null }),

  updateSettings: async (patch) => {
    if (get().isExecuting) {
      return;
    }

    const previous = get().settings;
    const next: AppSettings = { ...previous, ...patch };
    const hiddenChanged = previous.includeHiddenFiles !== next.includeHiddenFiles;
    const plannerChanged =
      previous.numericScope !== next.numericScope ||
      previous.collisionHandling !== next.collisionHandling ||
      previous.randomSuffixCase !== next.randomSuffixCase;

    set({ settings: next, settingsError: null });

    // Serialize saves so rapid toggles persist in order and roll back cleanly on error.
    const persistTask = settingsSaveQueue.then(async () => {
      try {
        await saveSettings(next);
      } catch (err) {
        const parsed = parseIpcError(err);
        try {
          const persisted = await loadSettings();
          set({
            settings: persisted,
            settingsError: `Failed to save settings: ${parsed.message}`,
          });
        } catch {
          set({
            settings: previous,
            settingsError: `Failed to save settings: ${parsed.message}`,
          });
        }
        return;
      }

      const current = get();
      if (hiddenChanged && current.activeFolder) {
        await current.loadFolder(current.activeFolder, {
          preserveExecutionState: true,
        });
      } else if (plannerChanged && current.scanResult) {
        current.recalculatePreview();
      }
    });

    settingsSaveQueue = persistTask.catch(() => {
      // Handled inside persistTask.
    });

    await persistTask;
  },

  chooseFolder: async () => {
    if (get().isExecuting) {
      return;
    }
    try {
      const chosen = await pickFolder(get().activeFolder ?? undefined);
      if (chosen) {
        await get().loadFolder(chosen);
      }
    } catch (err) {
      const parsed = parseIpcError(err);
      set({ scanError: parsed.message });
    }
  },

  loadFolder: async (folderPath, options) => {
    const preserveExecutionState = options?.preserveExecutionState ?? false;
    if (get().isExecuting && !preserveExecutionState) {
      return;
    }

    const reqId = ++scanRequestSeq;
    const { includeSubfolders, settings } = get();

    set((state) => ({
      isScanning: true,
      scanError: null,
      planError: null,
      executionError: preserveExecutionState ? state.executionError : null,
      // Reset progress to Idle only when loading a new folder, never during post-execution rescan.
      progress: preserveExecutionState ? state.progress : null,
    }));

    try {
      const result = await scanDirectory({
        rootDir: folderPath,
        includeSubfolders,
        includeHidden: settings.includeHiddenFiles,
      });

      if (reqId !== scanRequestSeq) {
        return;
      }

      set({
        activeFolder: result.rootDir,
        scanResult: result,
        isScanning: false,
        scanError: null,
      });

      get().recalculatePreview();
    } catch (err) {
      if (reqId !== scanRequestSeq) {
        return;
      }
      const parsed = parseIpcError(err);
      const friendlyMessage =
        parsed.code === "NOT_A_DIRECTORY"
          ? "Please select or drop a folder, not an individual file."
          : parsed.message;
      set({
        isScanning: false,
        scanError: friendlyMessage,
      });
    }
  },

  setScanError: (message) => set({ scanError: message }),

  setIncludeSubfolders: (include) => {
    if (get().isExecuting) {
      return;
    }
    set({ includeSubfolders: include });
    const folder = get().activeFolder;
    if (folder) {
      void get().loadFolder(folder, { preserveExecutionState: true });
    }
  },

  toggleCategory: (category) => {
    if (get().isExecuting) {
      return;
    }
    set((state) => {
      const exists = state.selectedCategories.includes(category);
      const next = exists
        ? state.selectedCategories.filter((c) => c !== category)
        : FILE_CATEGORY_ORDER.filter(
            (c) => c === category || state.selectedCategories.includes(c),
          );
      return { selectedCategories: next };
    });
    get().recalculatePreview();
  },

  selectAllCategories: () => {
    if (get().isExecuting) {
      return;
    }
    set({ selectedCategories: [...FILE_CATEGORY_ORDER] });
    get().recalculatePreview();
  },

  clearAllCategories: () => {
    if (get().isExecuting) {
      return;
    }
    set({ selectedCategories: [] });
    get().recalculatePreview();
  },

  setActiveMode: (mode) => {
    if (get().isExecuting) {
      return;
    }
    set({ activeMode: mode, prefixError: null, planError: null });
    get().recalculatePreview();
  },

  setPrefix: (prefix) => {
    if (get().isExecuting) {
      return;
    }
    set({ prefix });
    get().recalculatePreview({ debounceMs: 110 });
  },

  setRandomizeStrategyKind: (kind) => {
    if (get().isExecuting) {
      return;
    }
    set({ randomizeStrategyKind: kind });
    get().recalculatePreview();
  },

  setRandomLength: (length) => {
    if (get().isExecuting) {
      return;
    }
    set({ randomLength: clampRandomLength(length) });
    get().recalculatePreview();
  },

  reshuffle: () => {
    if (get().isExecuting) {
      return;
    }
    set({ seed: generateRandomSeed() });
    get().recalculatePreview();
  },

  setNormalizeSpaces: (normalize) => {
    if (get().isExecuting) {
      return;
    }
    set({ normalizeSpaces: normalize });
    get().recalculatePreview();
  },

  setCaseStyle: (style) => {
    if (get().isExecuting) {
      return;
    }
    set({ caseStyle: style });
    get().recalculatePreview();
  },

  recalculatePreview: (options) => {
    if (previewDebounceTimer !== null) {
      clearTimeout(previewDebounceTimer);
      previewDebounceTimer = null;
    }

    const execute = async () => {
      const state = get();
      if (!state.scanResult) {
        set({ plan: null, isPlanning: false, prefixError: null, planError: null });
        return;
      }

      const reqId = ++previewRequestSeq;
      set({ isPlanning: true, planError: null });

      const filter = buildFileFilter(state.selectedCategories);
      const mode = buildRenameMode(state);
      const plannerSettings = toPlannerSettings(state.settings);

      try {
        // Pass Rust-owned `files` and `siblingsByDir` verbatim without reshaping.
        const nextPlan = await previewPlan({
          files: state.scanResult.files,
          siblingsByDir: state.scanResult.siblingsByDir,
          filter,
          mode,
          settings: plannerSettings,
        });

        if (reqId !== previewRequestSeq) {
          return;
        }

        set({
          plan: nextPlan,
          isPlanning: false,
          prefixError: null,
          planError: null,
        });
      } catch (err) {
        if (reqId !== previewRequestSeq) {
          return;
        }
        const parsed = parseIpcError(err);
        if (parsed.code === "INVALID_PREFIX") {
          set({
            plan: null,
            isPlanning: false,
            prefixError: parsed.message,
            planError: null,
          });
        } else {
          set({
            plan: null,
            isPlanning: false,
            prefixError: null,
            planError: parsed.message,
          });
        }
      }
    };

    const delay = options?.debounceMs ?? 0;
    if (delay > 0) {
      previewDebounceTimer = setTimeout(() => {
        previewDebounceTimer = null;
        void execute();
      }, delay);
    } else {
      void execute();
    }
  },

  setActiveTab: (tab) => set({ activeTab: tab }),

  clearLogs: () => {
    if (get().isExecuting) {
      return;
    }
    set({ logs: [], lastSummary: null, executionError: null });
  },

  startProcessing: async () => {
    const state = get();
    if (
      state.isExecuting ||
      !state.plan ||
      state.plan.pendingCount === 0 ||
      state.prefixError !== null ||
      state.isScanning ||
      state.isPlanning
    ) {
      return;
    }

    // Pass verbatim Rust-produced RenamePlan back to `start_rename`.
    const planToExecute = state.plan;
    const folderToRescan = state.activeFolder;

    set({
      isExecuting: true,
      isCancelling: false,
      activeOperationKind: "rename",
      activeTab: "log",
      executionError: null,
      lastSummary: null,
      progress: {
        processed: 0,
        total: planToExecute.pendingCount,
        percentage: 0,
        phase: "preparing",
      },
    });

    const batcher = createRafEventBatcher(({ progress, logs }) => {
      set((current) => ({
        progress: progress ?? current.progress,
        logs: logs.length > 0 ? [...current.logs, ...logs] : current.logs,
      }));
    });

    try {
      const summary = await startRename(planToExecute, (event) => {
        batcher.push(event);
      });
      batcher.flushNow();

      set({
        lastSummary: summary,
        executionError: null,
      });
    } catch (err) {
      batcher.flushNow();
      const parsed = parseIpcError(err);
      set({ executionError: parsed.message });
    } finally {
      batcher.dispose();

      let undo: UndoAvailability = { ...EMPTY_UNDO_AVAILABILITY };
      try {
        undo = await getUndoAvailability();
      } catch {
        // Fallback to empty availability on error.
      }

      set({
        isExecuting: false,
        isCancelling: false,
        activeOperationKind: null,
        undoAvailability: undo,
      });

      // Rescan active folder to sync Preview with real disk state while preserving logs & final progress.
      if (folderToRescan) {
        await get().loadFolder(folderToRescan, { preserveExecutionState: true });
      }
    }
  },

  requestCancel: async () => {
    const state = get();
    if (!state.isExecuting || state.isCancelling || state.activeOperationKind === "recovery") {
      return;
    }
    set({ isCancelling: true });
    try {
      await cancelOperation();
    } catch {
      // Operation may have already settled.
    }
  },

  runUndoLastBatch: async () => {
    const state = get();
    if (state.isExecuting || !state.undoAvailability.available) {
      return;
    }

    const folderToRescan = state.activeFolder;
    const undoCount = state.undoAvailability.fileCount;

    set({
      isExecuting: true,
      isCancelling: false,
      activeOperationKind: "undo",
      activeTab: "log",
      executionError: null,
      lastSummary: null,
      progress: {
        processed: 0,
        total: undoCount,
        percentage: 0,
        phase: "preparing",
      },
    });

    const batcher = createRafEventBatcher(({ progress, logs }) => {
      set((current) => ({
        progress: progress ?? current.progress,
        logs: logs.length > 0 ? [...current.logs, ...logs] : current.logs,
      }));
    });

    try {
      const summary = await undoLastBatch((event) => {
        batcher.push(event);
      });
      batcher.flushNow();

      set({
        lastSummary: summary,
        executionError: null,
      });
    } catch (err) {
      batcher.flushNow();
      const parsed = parseIpcError(err);
      set({ executionError: parsed.message });
    } finally {
      batcher.dispose();

      let undo: UndoAvailability = { ...EMPTY_UNDO_AVAILABILITY };
      try {
        undo = await getUndoAvailability();
      } catch {
        // Keep safe empty fallback.
      }

      set({
        isExecuting: false,
        isCancelling: false,
        activeOperationKind: null,
        undoAvailability: undo,
      });

      // Rescan active folder without wiping logs or final progress.
      if (folderToRescan) {
        await get().loadFolder(folderToRescan, { preserveExecutionState: true });
      }
    }
  },

  restoreInterruptedBatch: async () => {
    if (get().isRecovering || get().isExecuting) {
      return;
    }
    set({
      isRecovering: true,
      isExecuting: true,
      activeOperationKind: "recovery",
      recoveryError: null,
    });

    try {
      const report = await recoverInterruptedBatch();
      set({
        recoveryReport: report,
        recoveryStatus: report.journalCleaned ? null : get().recoveryStatus,
        recoveryError: null,
      });
    } catch (err) {
      const parsed = parseIpcError(err);
      set({ recoveryError: parsed.message });
    } finally {
      set({
        isRecovering: false,
        isExecuting: false,
        activeOperationKind: null,
      });

      const folder = get().activeFolder;
      if (folder) {
        await get().loadFolder(folder, { preserveExecutionState: true });
      }
    }
  },

  dismissRecovery: async () => {
    if (get().isRecovering || get().isExecuting) {
      return;
    }
    set({
      isRecovering: true,
      isExecuting: true,
      activeOperationKind: "recovery",
      recoveryError: null,
    });

    try {
      await dismissRecoveryJournal();
      set({
        recoveryStatus: null,
        recoveryReport: null,
        recoveryError: null,
      });
    } catch (err) {
      const parsed = parseIpcError(err);
      set({ recoveryError: parsed.message });
    } finally {
      set({
        isRecovering: false,
        isExecuting: false,
        activeOperationKind: null,
      });
    }
  },

  closeRecoveryReport: () => {
    set({ recoveryReport: null, recoveryStatus: null, recoveryError: null });
  },
}));

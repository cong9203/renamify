/**
 * Exact 1-to-1 TypeScript wire types matching Rust `#[serde(rename_all = "camelCase")]`
 * and tagged-enum payloads in `src-tauri/src/core/` and `src-tauri/src/commands.rs`.
 */

export type FileCategory =
  | "images"
  | "videos"
  | "audio"
  | "documents"
  | "archives"
  | "others";

export const FILE_CATEGORY_ORDER: readonly FileCategory[] = [
  "images",
  "videos",
  "audio",
  "documents",
  "archives",
  "others",
] as const;

export const FILE_CATEGORY_LABELS: Record<FileCategory, string> = {
  images: "Images",
  videos: "Videos",
  audio: "Audio",
  documents: "Documents",
  archives: "Archives",
  others: "Others",
};

export interface ScannedFile {
  originalPath: string;
  parentDir: string;
  originalName: string;
  stem: string;
  extension: string;
  category: FileCategory;
  sizeBytes: number;
}

export interface ScanOptions {
  rootDir: string;
  includeSubfolders: boolean;
  includeHidden: boolean;
}

export interface ScanResult {
  rootDir: string;
  files: ScannedFile[];
  categoryCounts: Partial<Record<FileCategory, number>>;
  extensionCounts: Record<string, number>;
  siblingsByDir: Record<string, string[]>;
  skippedSystemCount: number;
  skippedHiddenCount: number;
  skippedSymlinkCount: number;
}

export type FilterSelection<T> =
  | { kind: "all" }
  | { kind: "none" }
  | { kind: "only"; values: T[] };

export interface FileFilter {
  categories: FilterSelection<FileCategory>;
  extensions: FilterSelection<string>;
}

export type NumericScope = "perFolder" | "global";

export type CollisionHandling = "skip" | "autoSuffix";

export type RandomSuffixCase = "lowercase" | "uppercase" | "mixed";

export interface PlannerSettings {
  numericScope: NumericScope;
  collisionHandling: CollisionHandling;
  randomSuffixCase: RandomSuffixCase;
}

export type RandomizeStrategy =
  | { kind: "numericOnly" }
  | { kind: "alphanumeric"; length: number }
  | { kind: "alphabetical"; length: number };

export type RandomizeStrategyKind = RandomizeStrategy["kind"];

/** Exact 5 locked case conversion styles for Mode 3 (`Case Converter`). */
export type CaseStyle =
  | "sentenceCase"
  | "lowerCase"
  | "upperCase"
  | "capitalizedCase"
  | "titleCase";

export interface CaseStyleOption {
  value: CaseStyle;
  label: string;
  example: string;
}

export const CASE_STYLE_OPTIONS: readonly CaseStyleOption[] = [
  {
    value: "sentenceCase",
    label: "Sentence case",
    example: "Summer trip photo",
  },
  {
    value: "lowerCase",
    label: "lower case",
    example: "summer trip photo",
  },
  {
    value: "upperCase",
    label: "UPPER CASE",
    example: "SUMMER TRIP PHOTO",
  },
  {
    value: "capitalizedCase",
    label: "Capitalized Case",
    example: "Summer Trip Photo",
  },
  {
    value: "titleCase",
    label: "Title Case",
    example: "Trip to the Beach",
  },
] as const;

export type RenameMode =
  | {
      mode: "randomize";
      prefix: string;
      strategy: RandomizeStrategy;
      seed: number | null;
    }
  | {
      mode: "cleanDots";
      normalizeSpaces: boolean;
    }
  | {
      mode: "caseConvert";
      style: CaseStyle;
    };

export type RenameModeKind = RenameMode["mode"];

export type SkipReason = "noOp" | "collision";

export type ValidationError =
  | { kind: "emptyOrWhitespace" }
  | { kind: "forbiddenCharacter"; value: string }
  | { kind: "controlCharacter"; value: number }
  | { kind: "trailingDotOrSpace" }
  | { kind: "reservedDeviceName"; value: string }
  | { kind: "tooLong"; value: { max: number; actual: number } };

export type PlanStatus =
  | { kind: "pending" }
  | { kind: "skipped"; reason: SkipReason }
  | { kind: "invalid"; reason: ValidationError };

export interface PlannedItem {
  originalPath: string;
  parentDir: string;
  originalName: string;
  targetName: string;
  targetPath: string;
  status: PlanStatus;
  collisionResolved: boolean;
}

export interface RenamePlan {
  items: PlannedItem[];
  pendingCount: number;
  skippedNoopCount: number;
  skippedCollisionCount: number;
  invalidCount: number;
}

export interface PreviewPlanRequest {
  files: ScannedFile[];
  siblingsByDir: Record<string, string[]>;
  filter: FileFilter | null;
  mode: RenameMode;
  settings: PlannerSettings;
}

export interface ErrorPayload {
  code: string;
  message: string;
}

export type ThemePreference = "system" | "light" | "dark";

export type AccentColor =
  | "blue"
  | "purple"
  | "pink"
  | "orange"
  | "green"
  | "graphite";

export const ACCENT_COLOR_OPTIONS: readonly {
  value: AccentColor;
  label: string;
  swatch: string;
}[] = [
  { value: "blue", label: "Blue", swatch: "#0071e3" },
  { value: "purple", label: "Purple", swatch: "#8e44ec" },
  { value: "pink", label: "Pink", swatch: "#e83e8c" },
  { value: "orange", label: "Orange", swatch: "#f57c00" },
  { value: "green", label: "Green", swatch: "#24a148" },
  { value: "graphite", label: "Graphite", swatch: "#6e6e73" },
] as const;

export interface AppSettings {
  theme: ThemePreference;
  accentColor: AccentColor;
  numericScope: NumericScope;
  collisionHandling: CollisionHandling;
  randomSuffixCase: RandomSuffixCase;
  includeHiddenFiles: boolean;
}

export const DEFAULT_APP_SETTINGS: AppSettings = {
  theme: "system",
  accentColor: "blue",
  numericScope: "perFolder",
  collisionHandling: "skip",
  randomSuffixCase: "lowercase",
  includeHiddenFiles: false,
};

export type BatchKind = "rename" | "undo";

export interface RecoveryEntry {
  originalPath: string;
  tempPath: string;
  targetPath: string;
}

export interface RecoveryStatus {
  hasPendingRecovery: boolean;
  journalCorrupted: boolean;
  batchId: string | null;
  createdAt: string | null;
  totalEntries: number;
  remainingTempFiles: RecoveryEntry[];
}

export interface RecoveryFailure {
  originalPath: string;
  reason: string;
}

export interface RecoveryReport {
  restoredCount: number;
  alreadyResolvedCount: number;
  failedItems: RecoveryFailure[];
  journalCleaned: boolean;
}

export interface UndoAvailability {
  available: boolean;
  batchId: string | null;
  fileCount: number;
  completedAt: string | null;
}

export const EMPTY_UNDO_AVAILABILITY: UndoAvailability = {
  available: false,
  batchId: null,
  fileCount: 0,
  completedAt: null,
};

export type ExecutionPhase =
  | "preparing"
  | "passOne"
  | "passTwo"
  | "rollingBack"
  | "completed"
  | "cancelled";

/** Exact 5 locked Activity Log tags emitted by the Rust executor. */
export type LogTag =
  | "[RENAMED]"
  | "[SKIPPED]"
  | "[FAILED]"
  | "[COMPLETED]"
  | "[UNDO]";

export interface ExecutionProgress {
  processed: number;
  total: number;
  percentage: number;
  phase: ExecutionPhase;
}

export interface ActivityLogEntry {
  timestamp: string;
  tag: LogTag;
  message: string;
  originalName: string | null;
  targetName: string | null;
}

export type ExecutionEvent =
  | { event: "progress"; data: ExecutionProgress }
  | { event: "log"; data: ActivityLogEntry };

export interface ExecutionSummary {
  batchId: string;
  kind: BatchKind;
  totalPlanned: number;
  renamedCount: number;
  skippedCount: number;
  failedCount: number;
  rolledBackCount: number;
  unresolvedCount: number;
  cancelled: boolean;
  undoAvailable: boolean;
}

/** Parses an unknown Tauri invoke rejection into a structured ErrorPayload. */
export function parseIpcError(err: unknown): ErrorPayload {
  if (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "message" in err &&
    typeof (err as Record<string, unknown>).code === "string" &&
    typeof (err as Record<string, unknown>).message === "string"
  ) {
    const payload = err as ErrorPayload;
    return { code: payload.code, message: payload.message };
  }

  if (err instanceof Error) {
    return { code: "UNKNOWN_ERROR", message: err.message };
  }

  if (typeof err === "string") {
    return { code: "UNKNOWN_ERROR", message: err };
  }

  return {
    code: "UNKNOWN_ERROR",
    message: "An unexpected error occurred while communicating with Renamify.",
  };
}

/** Formats a Rust ValidationError into a readable English explanation. */
export function formatValidationError(err: ValidationError): string {
  switch (err.kind) {
    case "emptyOrWhitespace":
      return "Resulting filename cannot be empty or whitespace-only.";
    case "forbiddenCharacter":
      return `Contains forbidden Windows character '${err.value}'.`;
    case "controlCharacter":
      return `Contains ASCII control character U+${err.value.toString(16).toUpperCase().padStart(4, "0")}.`;
    case "trailingDotOrSpace":
      return "Windows filenames cannot end with a dot or space.";
    case "reservedDeviceName":
      return `Uses reserved Windows device name '${err.value}'.`;
    case "tooLong":
      return `Exceeds Windows filename limit of ${err.value.max} characters (got ${err.value.actual}).`;
  }
}

/** Formats an RFC 3339 timestamp string into local HH:MM:SS for Activity Log display. */
export function formatLogTime(isoTimestamp: string): string {
  const date = new Date(isoTimestamp);
  if (Number.isNaN(date.getTime())) {
    return "--:--:--";
  }
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  const ss = String(date.getSeconds()).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

/** Formats an RFC 3339 timestamp string into a readable local date/time for dialogs. */
export function formatLocalDateTime(isoTimestamp: string | null): string {
  if (!isoTimestamp) {
    return "Unknown time";
  }
  const date = new Date(isoTimestamp);
  if (Number.isNaN(date.getTime())) {
    return isoTimestamp;
  }
  return date.toLocaleString("en-US", {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

/** Strips Windows extended-length prefix for clean UI display only. */
export function displayPath(path: string): string {
  if (path.startsWith("\\\\?\\UNC\\")) {
    return `\\\\${path.slice(8)}`;
  }
  if (path.startsWith("\\\\?\\")) {
    return path.slice(4);
  }
  return path;
}

/** Extracts the basename from a Windows or POSIX path for UI display. */
export function extractBaseName(path: string): string {
  const cleaned = displayPath(path).replace(/[\\/]+$/, "");
  const sepIdx = Math.max(cleaned.lastIndexOf("\\"), cleaned.lastIndexOf("/"));
  return sepIdx >= 0 ? cleaned.slice(sepIdx + 1) : cleaned;
}

/** Computes a relative subfolder label between rootDir and parentDir for Preview badges. */
export function getRelativeSubdir(rootDir: string, parentDir: string): string {
  const normRoot = displayPath(rootDir).replace(/[\\/]+$/, "");
  const normParent = displayPath(parentDir).replace(/[\\/]+$/, "");
  if (normParent.toLowerCase() === normRoot.toLowerCase()) {
    return "";
  }
  if (
    normParent.toLowerCase().startsWith(`${normRoot.toLowerCase()}\\`) ||
    normParent.toLowerCase().startsWith(`${normRoot.toLowerCase()}/`)
  ) {
    return normParent.slice(normRoot.length + 1);
  }
  return normParent;
}

/** Splits a Windows path into clean breadcrumb segments for UI display. */
export function splitPathBreadcrumbs(path: string): string[] {
  const cleaned = displayPath(path).trim();
  if (!cleaned) {
    return [];
  }
  if (cleaned.startsWith("\\\\")) {
    const parts = cleaned.slice(2).split(/[\\/]+/).filter(Boolean);
    if (parts.length === 0) {
      return [];
    }
    return [`\\\\${parts[0]}`, ...parts.slice(1)];
  }
  return cleaned.split(/[\\/]+/).filter(Boolean);
}

export function formatPhaseLabel(phase: ExecutionPhase | null): string {
  switch (phase) {
    case null:
      return "Idle";
    case "preparing":
      return "Preparing";
    case "passOne":
      return "Pass 1";
    case "passTwo":
      return "Pass 2";
    case "rollingBack":
      return "Rolling back";
    case "completed":
      return "Completed";
    case "cancelled":
      return "Cancelled";
  }
}

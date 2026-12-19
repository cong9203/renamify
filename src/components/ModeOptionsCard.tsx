import { Shuffle, WarningCircle } from "@phosphor-icons/react";
import { useAppStore } from "../stores/useAppStore";
import {
  CASE_STYLE_OPTIONS,
  type RandomizeStrategyKind,
  type RenameModeKind,
} from "../types/ipc";
import { OvalToggle, SegmentedControl } from "./ui/primitives";

const MODE_OPTIONS = [
  { value: "randomize", label: "Randomize" },
  { value: "cleanDots", label: "Clean Dots" },
  { value: "caseConvert", label: "Case Convert" },
] as const;

const STRATEGY_OPTIONS: readonly { value: RandomizeStrategyKind; label: string }[] = [
  { value: "numericOnly", label: "Numeric Only" },
  { value: "alphanumeric", label: "Alphanumeric" },
  { value: "alphabetical", label: "Alphabetical" },
];

const RANDOM_LENGTH_OPTIONS = [2, 3, 4, 5] as const;

export function ModeOptionsCard() {
  const activeMode = useAppStore((s) => s.activeMode);
  const prefix = useAppStore((s) => s.prefix);
  const randomizeStrategyKind = useAppStore((s) => s.randomizeStrategyKind);
  const randomLength = useAppStore((s) => s.randomLength);
  const normalizeSpaces = useAppStore((s) => s.normalizeSpaces);
  const caseStyle = useAppStore((s) => s.caseStyle);
  const prefixError = useAppStore((s) => s.prefixError);
  const isExecuting = useAppStore((s) => s.isExecuting);

  const setActiveMode = useAppStore((s) => s.setActiveMode);
  const setPrefix = useAppStore((s) => s.setPrefix);
  const setRandomizeStrategyKind = useAppStore((s) => s.setRandomizeStrategyKind);
  const setRandomLength = useAppStore((s) => s.setRandomLength);
  const reshuffle = useAppStore((s) => s.reshuffle);
  const setNormalizeSpaces = useAppStore((s) => s.setNormalizeSpaces);
  const setCaseStyle = useAppStore((s) => s.setCaseStyle);

  return (
    <section className="p-3">
      <div className="mb-2.5 flex items-center justify-between">
        <h2 className="text-[13.5px] font-semibold tracking-[-0.01em] text-[var(--text-primary)]">
          Rename Mode
        </h2>
      </div>

      <SegmentedControl<RenameModeKind>
        options={MODE_OPTIONS}
        value={activeMode}
        onChange={setActiveMode}
        disabled={isExecuting}
        size="sm"
        fullWidth
        ariaLabel="Rename Mode"
      />

      {/* Mode 1: Randomize & Rename */}
      {activeMode === "randomize" && (
        <div className="mt-3.5 space-y-3">
          {/* Prefix input */}
          <div>
            <div className="mb-1 flex items-center justify-between">
              <label
                htmlFor="randomize-prefix-input"
                className="text-[12.5px] font-medium text-[var(--text-secondary)]"
              >
                Prefix <span className="text-[var(--text-tertiary)]">(optional)</span>
              </label>
              {prefix.length > 0 && !isExecuting && (
                <button
                  type="button"
                  onClick={() => setPrefix("")}
                  className="cursor-pointer text-[11.5px] text-[var(--text-tertiary)] hover:text-[var(--text-primary)]"
                >
                  Clear
                </button>
              )}
            </div>
            <input
              id="randomize-prefix-input"
              type="text"
              value={prefix}
              disabled={isExecuting}
              onChange={(e) => setPrefix(e.target.value)}
              placeholder="e.g. vacation_"
              autoComplete="off"
              spellCheck={false}
              className={`w-full rounded-[8px] border bg-[var(--bg-inset)] px-2.5 py-2 font-mono text-[13px] text-[var(--text-primary)] placeholder:font-sans placeholder:text-[var(--text-tertiary)] focus:outline-none focus:ring-2 ${
                prefixError
                  ? "border-[var(--status-danger-fg)] focus:ring-[var(--status-danger-border)]"
                  : "border-[var(--border-subtle)] focus:border-[var(--accent)] focus:ring-[var(--accent-ring)]"
              } ${isExecuting ? "cursor-not-allowed opacity-55" : ""}`}
            />
            {prefixError && (
              <p
                role="alert"
                className="mt-1.5 flex items-start gap-1.5 text-[12px] leading-snug text-[var(--status-danger-fg)]"
              >
                <WarningCircle size={15} weight="fill" className="mt-[1px] shrink-0" />
                <span>{prefixError}</span>
              </p>
            )}
          </div>

          {/* Suffix strategy + compact icon-only Re-shuffle on one row */}
          <div>
            <span className="mb-1.5 block text-[12.5px] font-medium text-[var(--text-secondary)]">
              Suffix Strategy
            </span>
            <div className="flex items-center gap-1.5">
              <div className="grid min-w-0 flex-1 grid-cols-3 gap-1">
                {STRATEGY_OPTIONS.map((opt) => {
                  const isSelected = randomizeStrategyKind === opt.value;
                  return (
                    <button
                      key={opt.value}
                      type="button"
                      disabled={isExecuting}
                      onClick={() => setRandomizeStrategyKind(opt.value)}
                      className={`truncate rounded-[8px] border px-1.5 py-1.5 text-center text-[11.5px] font-medium transition-colors ${
                        isExecuting ? "cursor-not-allowed opacity-55" : "cursor-pointer"
                      } ${
                        isSelected
                          ? "border-[var(--accent-soft-border)] bg-[var(--accent-soft)] text-[var(--accent)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>

              <button
                type="button"
                onClick={reshuffle}
                disabled={isExecuting}
                aria-label="Re-shuffle"
                title="Re-shuffle"
                className={`flex h-[32px] w-[32px] shrink-0 items-center justify-center rounded-[8px] border border-[var(--border-strong)] bg-[var(--bg-control)] text-[var(--accent)] transition-colors ${
                  isExecuting
                    ? "cursor-not-allowed opacity-50"
                    : "cursor-pointer hover:bg-[var(--bg-control-hover)] active:bg-[var(--bg-control-active)]"
                }`}
              >
                <Shuffle size={16} weight="regular" />
              </button>
            </div>
          </div>

          {/* Bounded length selector (2..=5) for Alphanumeric / Alphabetical */}
          {randomizeStrategyKind !== "numericOnly" && (
            <div className="flex items-center justify-between gap-2">
              <span className="text-[12.5px] font-medium text-[var(--text-secondary)]">
                Suffix Length
              </span>
              <div className="inline-flex items-center gap-1">
                {RANDOM_LENGTH_OPTIONS.map((len) => {
                  const active = randomLength === len;
                  return (
                    <button
                      key={len}
                      type="button"
                      disabled={isExecuting}
                      onClick={() => setRandomLength(len)}
                      className={`h-8 w-8 rounded-[8px] border font-mono text-[12.5px] font-medium transition-colors ${
                        isExecuting ? "cursor-not-allowed opacity-55" : "cursor-pointer"
                      } ${
                        active
                          ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-fg)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-inset)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {len}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}

      {/* Mode 2: Clean & Replace Dots */}
      {activeMode === "cleanDots" && (
        <div className="mt-3.5 space-y-3">
          <div className="rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-inset)] px-3 py-2.5 text-[12.5px] leading-relaxed text-[var(--text-secondary)]">
            Replaces dots (<code className="font-mono text-[var(--text-primary)]">.</code>),
            hyphens (<code className="font-mono text-[var(--text-primary)]">-</code>), and
            underscores (<code className="font-mono text-[var(--text-primary)]">_</code>) in
            each filename stem with spaces while preserving file extensions.
          </div>

          <div className="flex items-center justify-between gap-3 pt-1">
            <div className="min-w-0">
              <label
                htmlFor="normalize-spaces-toggle"
                className={`block text-[13px] font-medium text-[var(--text-primary)] ${
                  isExecuting ? "opacity-55" : "cursor-pointer"
                }`}
              >
                Normalize Spaces
              </label>
              <p className="text-[11.5px] text-[var(--text-tertiary)]">
                Collapse consecutive spaces and trim edges
              </p>
            </div>
            <OvalToggle
              id="normalize-spaces-toggle"
              checked={normalizeSpaces}
              onChange={setNormalizeSpaces}
              disabled={isExecuting}
              label="Normalize Spaces"
            />
          </div>
        </div>
      )}

      {/* Mode 3: Case Converter (strictly 5 styles) */}
      {activeMode === "caseConvert" && (
        <div className="mt-3.5 space-y-1.5">
          {CASE_STYLE_OPTIONS.map((opt) => {
            const isSelected = caseStyle === opt.value;
            return (
              <button
                key={opt.value}
                type="button"
                disabled={isExecuting}
                onClick={() => setCaseStyle(opt.value)}
                className={`flex w-full items-center justify-between gap-2 rounded-[8px] border px-3 py-2 text-left transition-colors ${
                  isExecuting ? "cursor-not-allowed opacity-55" : "cursor-pointer"
                } ${
                  isSelected
                    ? "border-[var(--accent-soft-border)] bg-[var(--accent-soft)]"
                    : "border-[var(--border-subtle)] bg-[var(--bg-inset)] hover:border-[var(--border-strong)]"
                }`}
              >
                <span
                  className={`text-[13px] font-medium ${
                    isSelected ? "text-[var(--accent)]" : "text-[var(--text-primary)]"
                  }`}
                >
                  {opt.label}
                </span>
                <span className="truncate font-mono text-[11.5px] text-[var(--text-tertiary)]">
                  {opt.example}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </section>
  );
}

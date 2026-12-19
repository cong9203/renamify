import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";

interface CardProps {
  children: ReactNode;
  className?: string;
}

/** Grouped inset macOS 27 card (`12px` radius, crisp hairline border, solid surface). */
export function Card({ children, className = "" }: CardProps) {
  return (
    <section
      className={`rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] shadow-[var(--shadow-card)] ${className}`}
    >
      {children}
    </section>
  );
}

interface OvalToggleProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  label?: string;
  id?: string;
}

/** Accessible macOS-style oval toggle switch. */
export function OvalToggle({
  checked,
  onChange,
  disabled = false,
  label,
  id,
}: OvalToggleProps) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => {
        if (!disabled) {
          onChange(!checked);
        }
      }}
      className={`relative inline-flex h-[20px] w-[36px] shrink-0 items-center rounded-full transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-ring)] ${
        disabled ? "cursor-not-allowed opacity-45" : "cursor-pointer"
      } ${checked ? "bg-[var(--accent)]" : "bg-[var(--bg-toggle-off)]"}`}
    >
      <span
        className={`pointer-events-none inline-block h-[16px] w-[16px] rounded-full bg-white shadow-[0_1px_2px_rgba(0,0,0,0.22)] transition-transform duration-150 ${
          checked ? "translate-x-[18px]" : "translate-x-[2px]"
        }`}
      />
    </button>
  );
}

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  badge?: string | number;
}

interface SegmentedControlProps<T extends string> {
  options: readonly SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  size?: "xs" | "sm" | "md";
  fullWidth?: boolean;
  ariaLabel?: string;
}

/** Pill segmented control with smooth sliding macOS-style active indicator. */
export function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
  disabled = false,
  size = "md",
  fullWidth = false,
  ariaLabel,
}: SegmentedControlProps<T>) {
  const containerRef = useRef<HTMLDivElement>(null);
  const buttonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const [thumbStyle, setThumbStyle] = useState<{
    left: number;
    width: number;
    ready: boolean;
  }>({ left: 0, width: 0, ready: false });

  const paddingClass =
    size === "xs"
      ? "px-2.5 py-0 h-full text-[11.5px]"
      : size === "sm"
        ? "px-2.5 py-1.5 text-[12.5px]"
        : "px-3.5 py-1.5 text-[13.5px]";
  const badgeClass =
    size === "xs" ? "px-1.5 py-[1px] text-[10px]" : "px-1.5 py-[1px] text-[11px]";
  const trackHeightClass = size === "xs" ? "h-[30px]" : "";

  const measureThumb = useCallback(() => {
    const activeButton = buttonRefs.current.get(value);
    const container = containerRef.current;
    if (!activeButton || !container) {
      return;
    }
    const left = activeButton.offsetLeft;
    const width = activeButton.offsetWidth;
    setThumbStyle((prev) =>
      prev.left === left && prev.width === width && prev.ready
        ? prev
        : { left, width, ready: true },
    );
  }, [value]);

  useLayoutEffect(() => {
    measureThumb();
  }, [measureThumb, options]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container || typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const observer = new ResizeObserver(() => {
      measureThumb();
    });
    observer.observe(container);
    return () => observer.disconnect();
  }, [measureThumb]);

  return (
    <div
      ref={containerRef}
      role="tablist"
      aria-label={ariaLabel}
      className={`relative inline-flex items-center rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-segment-track)] p-[2px] ${trackHeightClass} ${
        fullWidth ? "w-full" : ""
      } ${disabled ? "opacity-55" : ""}`}
    >
      {/* Sliding active thumb */}
      {thumbStyle.ready && (
        <span
          aria-hidden="true"
          className="segmented-thumb pointer-events-none absolute top-[2px] bottom-[2px] left-0 rounded-[6px] bg-[var(--bg-segment-thumb)] shadow-[var(--shadow-thumb)]"
          style={{
            transform: `translateX(${thumbStyle.left}px)`,
            width: `${thumbStyle.width}px`,
          }}
        />
      )}

      {options.map((opt) => {
        const isActive = opt.value === value;
        return (
          <button
            key={opt.value}
            ref={(el) => {
              if (el) {
                buttonRefs.current.set(opt.value, el);
              } else {
                buttonRefs.current.delete(opt.value);
              }
            }}
            type="button"
            role="tab"
            aria-selected={isActive}
            disabled={disabled}
            onClick={() => {
              if (!disabled && opt.value !== value) {
                onChange(opt.value);
              }
            }}
            className={`relative z-10 inline-flex items-center justify-center gap-1.5 rounded-[8px] font-medium transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-ring)] ${paddingClass} ${
              fullWidth ? "flex-1" : ""
            } ${disabled ? "cursor-not-allowed" : "cursor-pointer"} ${
              isActive
                ? "text-[var(--text-primary)]"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            } ${!thumbStyle.ready && isActive ? "bg-[var(--bg-segment-thumb)] shadow-[var(--shadow-thumb)]" : ""}`}
          >
            <span className="truncate">{opt.label}</span>
            {opt.badge !== undefined && (
              <span
                className={`rounded-full font-mono leading-none transition-colors duration-150 ${badgeClass} ${
                  isActive
                    ? "bg-[var(--accent-soft)] text-[var(--accent)]"
                    : "bg-[var(--bg-control-hover)] text-[var(--text-tertiary)]"
                }`}
              >
                {opt.badge}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

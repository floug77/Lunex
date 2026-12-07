import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "@/lib/utils";

export interface SegmentedOption<T extends string> {
  value: T;
  label?: string;
  icon?: LucideIcon;
  ariaLabel?: string;
}

interface Props<T extends string> {
  value: T;
  options: SegmentedOption<T>[];
  onChange: (value: T) => void;
  className?: string;
  disabled?: boolean;
  /** Compact variant used for dense tab bars. */
  size?: "sm" | "md";
  /** Split the available width equally between the options. */
  fill?: boolean;
}

/**
 * Pill switch with a sliding indicator. Used for tabs, filters and mode
 * switches so every segmented control in the launcher moves the same way.
 *
 * The indicator is measured from the active button, so labels can have
 * different widths and the bar can scroll when there are many tabs.
 */
export function Segmented<T extends string>({
  value,
  options,
  onChange,
  className,
  disabled,
  size = "md",
  fill = true,
}: Props<T>) {
  const containerRef = useRef<HTMLDivElement>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const [indicator, setIndicator] = useState<{ left: number; width: number }>();

  const measure = useCallback(() => {
    const container = containerRef.current;
    const button = buttons.current.get(value);
    if (!container || !button) {
      setIndicator(undefined);
      return;
    }
    const containerRect = container.getBoundingClientRect();
    const buttonRect = button.getBoundingClientRect();
    setIndicator({
      left: buttonRect.left - containerRect.left + container.scrollLeft,
      width: buttonRect.width,
    });
  }, [value]);

  useLayoutEffect(() => {
    measure();
    const container = containerRef.current;
    const button = buttons.current.get(value);
    if (!container || !button) return;
    const observer = new ResizeObserver(measure);
    observer.observe(container);
    observer.observe(button);
    return () => observer.disconnect();
  }, [measure, options.length, size, fill]);

  useEffect(() => {
    const container = containerRef.current;
    const button = buttons.current.get(value);
    if (!container || !button) return;
    if (container.scrollWidth <= container.clientWidth) return;
    const left = button.offsetLeft;
    const right = left + button.offsetWidth;
    if (left < container.scrollLeft) {
      container.scrollTo({ left: Math.max(left - 8, 0), behavior: "smooth" });
    } else if (right > container.scrollLeft + container.clientWidth) {
      container.scrollTo({
        left: right - container.clientWidth + 8,
        behavior: "smooth",
      });
    }
  }, [value, options.length]);

  const pad = size === "sm" ? "p-1" : "p-1.5";
  const gap = size === "sm" ? "gap-0.5" : "gap-1";
  const text = size === "sm" ? "text-[12px]" : "text-[13px]";
  const itemPad = size === "sm" ? "px-3 py-1.5" : "px-4 py-2";
  const inset = size === "sm" ? "inset-y-1" : "inset-y-1.5";

  return (
    <div
      ref={containerRef}
      role="tablist"
      className={cn(
        "relative flex max-w-full items-center overflow-x-auto rounded-full bg-surface-high scrollbar-none",
        pad,
        gap,
        className,
      )}
    >
      {indicator ? (
        <span
          aria-hidden
          className={cn(
            "pointer-events-none absolute left-0 rounded-full bg-secondary shadow-sm transition-[transform,width] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]",
            inset,
          )}
          style={{
            width: indicator.width,
            transform: `translateX(${indicator.left}px)`,
          }}
        />
      ) : null}
      {options.map((option) => {
        const active = option.value === value;
        const Icon = option.icon;
        const label = option.label ?? "";
        return (
          <button
            key={option.value}
            ref={(node) => {
              if (node) buttons.current.set(option.value, node);
              else buttons.current.delete(option.value);
            }}
            type="button"
            role="tab"
            aria-selected={active}
            aria-label={option.ariaLabel ?? (label ? undefined : option.value)}
            disabled={disabled}
            onClick={() => onChange(option.value)}
            className={cn(
              "relative z-10 inline-flex min-w-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-full font-semibold transition-colors duration-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-1 focus-visible:ring-offset-background disabled:pointer-events-none disabled:opacity-50",
              text,
              itemPad,
              fill ? "flex-1 basis-0" : "shrink-0",
              active
                ? "text-secondary-foreground"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {Icon ? <Icon className="h-4 w-4 shrink-0" /> : null}
            {label ? <span className="truncate">{label}</span> : null}
          </button>
        );
      })}
    </div>
  );
}

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { cn } from "@/lib/utils";

interface Props {
  children: ReactNode;
  className?: string;
  /** Transition duration in milliseconds. */
  duration?: number;
}

/**
 * Animates its own height whenever the content changes size, so panels can
 * grow or shrink smoothly when switching between forms.
 */
export function SmoothHeight({ children, className, duration = 420 }: Props) {
  const inner = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState<number>();
  const [ready, setReady] = useState(false);


  useLayoutEffect(() => {
    const element = inner.current;
    if (!element) return;
    const update = () => setHeight(element.getBoundingClientRect().height);
    update();
    const observer = new ResizeObserver(update);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const frame = requestAnimationFrame(() => setReady(true));
    return () => cancelAnimationFrame(frame);
  }, []);

  return (
    <div
      className={cn("overflow-hidden", className)}
      style={{
        height,
        transitionProperty: ready ? "height" : undefined,
        transitionDuration: ready ? `${duration}ms` : undefined,
        transitionTimingFunction: "cubic-bezier(0.22, 1, 0.36, 1)",
      }}
    >
      <div ref={inner}>{children}</div>
    </div>
  );
}

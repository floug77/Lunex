import { useEffect, useState } from "react";

/**
 * Keeps the last non-null value alive briefly after it is cleared.
 *
 * Dialogs unmount their content only after the exit animation finishes, so
 * bound data cleared on close would otherwise collapse the surface into an
 * empty strip mid-animation. Rendering from the retained value keeps the
 * final frame stable while the dialog fades out.
 */
export function useRetainedValue<T>(value: T | null, holdMs = 320): T | null {
  const [retained, setRetained] = useState<T | null>(value);

  useEffect(() => {
    if (value !== null) {
      setRetained(value);
      return;
    }
    const timer = window.setTimeout(() => setRetained(null), holdMs);
    return () => window.clearTimeout(timer);
  }, [value, holdMs]);

  return value ?? retained;
}

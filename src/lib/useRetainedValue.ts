import { useEffect, useState } from "react";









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

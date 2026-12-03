import { useEffect, useState } from "react";
import { api } from "./api";

const cache = new Map<string, string>();
const listeners = new Set<() => void>();

export function clearImageCache(path?: string | null) {
  if (path) cache.delete(path);
  else cache.clear();
  for (const notify of listeners) notify();
}

export function useImageSrc(path: string | null | undefined) {
  const [src, setSrc] = useState<string | null>(() =>
    path ? (cache.get(path) ?? null) : null,
  );
  const [cacheVersion, setCacheVersion] = useState(0);

  useEffect(() => {
    const listener = () => setCacheVersion((version) => version + 1);
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);

  useEffect(() => {
    let active = true;
    if (!path) {
      setSrc(null);
      return;
    }
    const cached = cache.get(path);
    if (cached) {
      setSrc(cached);
      return;
    }
    setSrc(null);
    api
      .readImage(path)
      .then((data) => {
        cache.set(path, data);
        if (active) setSrc(data);
      })
      .catch(() => {
        if (active) setSrc(null);
      });
    return () => {
      active = false;
    };
  }, [path, cacheVersion]);

  return src;
}

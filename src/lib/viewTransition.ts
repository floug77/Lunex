import { flushSync } from "react-dom";

const KEY = "lunex.shared-element";

export function sharedElementName(source: string, id: string): string {
  return `shared-${source}-${id}`.replace(/[^a-zA-Z0-9_-]/g, "-");
}

export function rememberSharedElement(source: string, id: string) {
  try {
    sessionStorage.setItem(KEY, `${source}|${id}`);
  } catch {
  }
}

export function takeSharedElement(): { source: string; id: string } | null {
  try {
    const raw = sessionStorage.getItem(KEY);
    if (!raw) return null;
    sessionStorage.removeItem(KEY);
    const [source, id] = raw.split("|");
    return source && id ? { source, id } : null;
  } catch {
    return null;
  }
}

function supportsViewTransition(): boolean {
  return typeof document !== "undefined" && "startViewTransition" in document;
}

export function runSharedTransition(update: () => void) {
  const media =
    typeof window !== "undefined"
      ? window.matchMedia?.("(prefers-reduced-motion: reduce)")
      : null;
  const reduced =
    typeof document !== "undefined" &&
    (document.documentElement.classList.contains("reduce-motion") ||
      Boolean(media?.matches));

  if (!supportsViewTransition() || reduced) {
    update();
    return;
  }

  const doc = document as Document & {
    startViewTransition: (callback: () => void) => unknown;
  };
  doc.startViewTransition(() => {
    flushSync(update);
  });
}


import { useSyncExternalStore } from "react";
import type { ProjectSummary } from "@/types";

const STORAGE_KEY = "lunex.favorites";

export interface FavoriteProject extends ProjectSummary {
  addedAt: number;
}

type Listener = () => void;

let cache: FavoriteProject[] | null = null;
const listeners = new Set<Listener>();

export function favoriteKey(source: string, id: string): string {
  return `${source}:${id}`;
}

function parse(raw: string | null): FavoriteProject[] {
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((item): item is FavoriteProject => {
      if (!item || typeof item !== "object") return false;
      const record = item as Record<string, unknown>;
      return (
        typeof record.id === "string" &&
        typeof record.source === "string" &&
        typeof record.name === "string"
      );
    });
  } catch {
    return [];
  }
}

function load(): FavoriteProject[] {
  if (cache) return cache;
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(STORAGE_KEY);
  } catch {
    raw = null;
  }
  cache = parse(raw);
  return cache;
}

function commit(next: FavoriteProject[]) {
  cache = next;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useFavorites(): FavoriteProject[] {
  return useSyncExternalStore(subscribe, load, load);
}

export function isFavorite(source: string, id: string): boolean {
  const key = favoriteKey(source, id);
  return load().some((item) => favoriteKey(item.source, item.id) === key);
}

export function toggleFavorite(project: ProjectSummary): boolean {
  const key = favoriteKey(project.source, project.id);
  const current = load();
  const exists = current.some(
    (item) => favoriteKey(item.source, item.id) === key,
  );
  if (exists) {
    commit(
      current.filter((item) => favoriteKey(item.source, item.id) !== key),
    );
    return false;
  }
  commit([
    {
      ...project,
      gameVersions: [],
      loaders: [],
      categories: project.categories.slice(0, 6),
      addedAt: Date.now(),
    },
    ...current,
  ]);
  return true;
}

export function removeFavorite(source: string, id: string) {
  const key = favoriteKey(source, id);
  commit(load().filter((item) => favoriteKey(item.source, item.id) !== key));
}

export function clearFavorites() {
  commit([]);
}

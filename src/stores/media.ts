import { create } from "zustand";
import { api } from "@/lib/api";
import { onEvent } from "@/lib/events";
import type { MediaSnapshot } from "@/types";

const EMPTY: MediaSnapshot = {
  active: false,
  title: "",
  artist: "",
  album: "",
  app: "",
  sessionId: "",
  sessions: [],
  playing: false,
  positionMs: 0,
  durationMs: 0,
  volume: 1,
  muted: false,
  appVolume: false,
  hasThumbnail: false,
  canNext: false,
  canPrev: false,
  canToggle: false,
  canSeek: false,
  artVersion: 0,
  art: null,
};

interface MediaStore {

  snapshot: MediaSnapshot;

  art: string | null;

  receivedAt: number;
  apply: (snapshot: MediaSnapshot) => void;

  subscribe: () => void;
}

let unlistenMedia: (() => void) | null = null;

export const useMediaStore = create<MediaStore>()((set, get) => ({
  snapshot: EMPTY,
  art: null,
  receivedAt: 0,

  apply: (snapshot) => {
    const previous = get();

    const art =
      snapshot.art ??
      (snapshot.artVersion === previous.snapshot.artVersion ? previous.art : null);
    set({ snapshot, art, receivedAt: Date.now() });
  },

  subscribe: () => {
    void api
      .mediaStatus()
      .then((snapshot) => get().apply(snapshot))
      .catch(() => {

      });
    if (unlistenMedia) return;
    onEvent("media:changed", (snapshot) => get().apply(snapshot))
      .then((fn) => {
        unlistenMedia = fn;
      })
      .catch(() => {

      });
  },
}));

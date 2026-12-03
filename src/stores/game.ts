import { create } from "zustand";
import type {
  GameCrash,
  GameLog,
  GameStarted,
  GameStatus,
  GameStopped,
} from "@/types";

const MAX_LINES = 5000;

interface GameStore {
  running: boolean;
  instanceId: string | null;
  pid: number;
  startedAt: number | null;
  logs: Record<string, string[]>;
  crash: GameCrash | null;
  lastStopped: GameStopped | null;
  setStatus: (status: GameStatus) => void;
  started: (event: GameStarted) => void;
  appendLog: (event: GameLog) => void;
  stopped: (event: GameStopped) => void;
  setCrash: (crash: GameCrash | null) => void;
  clearLogs: (instanceId: string) => void;
}

export const useGameStore = create<GameStore>()((set) => ({
  running: false,
  instanceId: null,
  pid: 0,
  startedAt: null,
  logs: {},
  crash: null,
  lastStopped: null,

  setStatus: (status) =>
    set({
      running: status.running,
      instanceId: status.instanceId,
      pid: status.pid,
    }),

  started: (event) =>
    set({
      running: true,
      instanceId: event.instanceId,
      pid: event.pid,
      startedAt: event.startedAt,
      crash: null,
      logs: { ...{}, [event.instanceId]: [] },
    }),

  appendLog: (event) =>
    set((state) => {
      const current = state.logs[event.instanceId] ?? [];
      const next =
        current.length >= MAX_LINES
          ? [...current.slice(current.length - MAX_LINES + 1), event.line]
          : [...current, event.line];
      return { logs: { ...state.logs, [event.instanceId]: next } };
    }),

  stopped: (event) =>
    set({
      running: false,
      instanceId: null,
      pid: 0,
      startedAt: null,
      lastStopped: event,
    }),

  setCrash: (crash) => set({ crash }),

  clearLogs: (instanceId) =>
    set((state) => ({ logs: { ...state.logs, [instanceId]: [] } })),
}));

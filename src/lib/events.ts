import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  DownloadFinished,
  DownloadProgress,
  GameCrash,
  GameLog,
  GameStarted,
  GameStopped,
  LoginEvent,
  MediaSnapshot,
  TaskProgress,
} from "@/types";

export interface EventMap {
  "download:progress": DownloadProgress;
  "download:finished": DownloadFinished;
  "task:progress": TaskProgress;
  "game:started": GameStarted;
  "game:log": GameLog;
  "game:stopped": GameStopped;
  "game:crash": GameCrash;
  "auth:device-result": LoginEvent;
  "instances:changed": unknown;
  "mods:changed": string;
  "settings:changed": unknown;
  "media:changed": MediaSnapshot;
  "deep-link:url": string[];
  "single-instance:args": string[];
}

export function onEvent<K extends keyof EventMap>(
  event: K,
  handler: (payload: EventMap[K]) => void,
): Promise<UnlistenFn> {
  return listen<EventMap[K]>(event, (event) => handler(event.payload));
}

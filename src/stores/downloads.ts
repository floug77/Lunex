import { create } from "zustand";
import type {
  DownloadFinished,
  DownloadProgress,
  TaskProgress,
} from "@/types";

export interface FinishedJob extends DownloadFinished {
  at: number;
}

interface DownloadsStore {
  open: boolean;
  jobs: Record<string, DownloadProgress>;
  tasks: Record<string, TaskProgress>;
  finished: FinishedJob[];
  setOpen: (open: boolean) => void;
  toggle: () => void;
  upsert: (progress: DownloadProgress) => void;
  complete: (finished: DownloadFinished) => void;
  setTask: (task: TaskProgress) => void;
  dropTask: (id: string) => void;
  cancelJobLocal: (jobId: string) => void;
  clearFinished: () => void;
}

export const useDownloadsStore = create<DownloadsStore>()((set) => ({
  open: false,
  jobs: {},
  tasks: {},
  finished: [],

  setOpen: (open) => set({ open }),
  toggle: () => set((state) => ({ open: !state.open })),

  upsert: (progress) =>
    set((state) => {
      if (state.finished.some((item) => item.jobId === progress.jobId)) {
        return {};
      }
      return { jobs: { ...state.jobs, [progress.jobId]: progress } };
    }),

  complete: (finished) =>
    set((state) => {
      const jobs = { ...state.jobs };
      delete jobs[finished.jobId];
      return {
        jobs,
        finished: [{ ...finished, at: Date.now() }, ...state.finished].slice(
          0,
          60,
        ),
      };
    }),

  setTask: (task) => {
    set((state) => ({ tasks: { ...state.tasks, [task.id]: task } }));
    if (task.progress >= 1) {
      window.setTimeout(() => {
        set((state) => {
          const current = state.tasks[task.id];
          if (!current || current.progress < 1) return {};
          const tasks = { ...state.tasks };
          delete tasks[task.id];
          return { tasks };
        });
      }, 4000);
    }
  },

  dropTask: (id) =>
    set((state) => {
      const tasks = { ...state.tasks };
      delete tasks[id];
      return { tasks };
    }),

  cancelJobLocal: (jobId) =>
    set((state) => {
      const jobs = { ...state.jobs };
      delete jobs[jobId];
      return { jobs };
    }),

  clearFinished: () => set({ finished: [] }),
}));

export function activeJobList(
  jobs: Record<string, DownloadProgress>,
): DownloadProgress[] {
  return Object.values(jobs).sort((a, b) => a.label.localeCompare(b.label));
}

import { create } from "zustand";
import i18n from "@/i18n";
import { api } from "@/lib/api";
import { parseError } from "@/lib/errors";
import type {
  AccountRecord,
  Bootstrap,
  Instance,
  LunexAccount,
  Settings,
  SystemInfo,
} from "@/types";

const SELECTED_KEY = "lunex.selectedInstance";

function sortInstances(list: Instance[]): Instance[] {
  return [...list].sort((a, b) => {
    const aTime = a.lastPlayed ?? 0;
    const bTime = b.lastPlayed ?? 0;
    if (aTime !== bTime) return bTime - aTime;
    return b.createdAt - a.createdAt;
  });
}

function readSelected(): string | null {
  try {
    return localStorage.getItem(SELECTED_KEY);
  } catch {
    return null;
  }
}

function storeSelected(id: string | null) {
  try {
    if (id) localStorage.setItem(SELECTED_KEY, id);
    else localStorage.removeItem(SELECTED_KEY);
  } catch {
  }
}

const CUSTOM_ACCENT_VARS = [
  "--primary",
  "--primary-foreground",
  "--primary-container",
  "--on-primary-container",
  "--secondary",
  "--secondary-foreground",
  "--secondary-container",
  "--on-secondary-container",
  "--ring",
  "--accent",
  "--accent-foreground",
] as const;

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

function hexToHsl(hex: string): { h: number; s: number; l: number } {
  const r = parseInt(hex.slice(1, 3), 16) / 255;
  const g = parseInt(hex.slice(3, 5), 16) / 255;
  const b = parseInt(hex.slice(5, 7), 16) / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  let h = 0;
  let s = 0;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
  }
  return { h: Math.round(h), s: Math.round(s * 100), l: Math.round(l * 100) };
}

function applyCustomAccent(hex: string | undefined, dark: boolean): boolean {
  const root = document.documentElement;
  if (!hex || !/^#[0-9a-f]{6}$/i.test(hex)) {
    for (const name of CUSTOM_ACCENT_VARS) root.style.removeProperty(name);
    return false;
  }
  const { h, s, l } = hexToHsl(hex);
  const neutral = s <= 8;
  const hue = neutral ? 0 : h;
  const chroma = neutral ? 0 : clamp(s, 24, 96);
  const primaryLight = neutral ? clamp(l, 4, 42) : clamp(l, 24, 46);
  const primaryDark = neutral ? clamp(l + 72, 66, 86) : clamp(l + 32, 66, 82);
  const vars: Record<string, string> = dark
    ? {
        "--primary": `${hue} ${neutral ? 0 : clamp(s - 6, 42, 82)}% ${primaryDark}%`,
        "--primary-foreground": `${hue} ${neutral ? 0 : 62}% ${neutral ? 10 : 14}%`,
        "--primary-container": `${hue} ${neutral ? 0 : clamp(s, 52, 88)}% ${neutral ? 22 : 26}%`,
        "--on-primary-container": `${hue} ${neutral ? 0 : clamp(s * 0.85, 46, 92)}% ${neutral ? 90 : 88}%`,
        "--secondary": `${hue} ${neutral ? 0 : clamp(s * 0.5, 26, 48)}% ${neutral ? 20 : 24}%`,
        "--secondary-foreground": `${hue} ${neutral ? 0 : clamp(s * 0.8, 46, 90)}% 88%`,
        "--secondary-container": `${hue} ${neutral ? 0 : clamp(s * 0.45, 24, 44)}% ${neutral ? 25 : 24}%`,
        "--on-secondary-container": `${hue} ${neutral ? 0 : clamp(s * 0.7, 40, 82)}% ${neutral ? 90 : 86}%`,
        "--ring": `${hue} ${neutral ? 0 : clamp(s - 6, 42, 82)}% ${primaryDark}%`,
        "--accent": `${hue} ${neutral ? 0 : 30}% ${neutral ? 21 : 20}%`,
        "--accent-foreground": `${hue} ${neutral ? 0 : clamp(s * 0.75, 44, 88)}% ${neutral ? 94 : 92}%`,
      }
    : {
        "--primary": `${hue} ${chroma}% ${primaryLight}%`,
        "--primary-foreground": "0 0% 100%",
        "--primary-container": `${hue} ${neutral ? 0 : clamp(s, 52, 98)}% ${neutral ? clamp(l + 78, 82, 93) : clamp(l + 68, 84, 92)}%`,
        "--on-primary-container": `${hue} ${neutral ? 0 : chroma}% ${neutral ? 16 : 16}%`,
        "--secondary": `${hue} ${neutral ? 0 : clamp(s * 0.65, 42, 92)}% ${neutral ? 90 : 88}%`,
        "--secondary-foreground": `${hue} ${neutral ? 0 : clamp(s, 50, 100)}% ${neutral ? 18 : 18}%`,
        "--secondary-container": `${hue} ${neutral ? 0 : clamp(s, 55, 100)}% ${neutral ? clamp(l + 74, 80, 92) : clamp(l + 62, 82, 90)}%`,
        "--on-secondary-container": `${hue} ${neutral ? 0 : clamp(s, 50, 100)}% ${neutral ? 14 : 15}%`,
        "--ring": `${hue} ${chroma}% ${primaryLight}%`,
        "--accent": `${hue} ${neutral ? 0 : clamp(s * 0.75, 36, 92)}% ${neutral ? 93 : 92}%`,
        "--accent-foreground": `${hue} ${neutral ? 0 : clamp(s, 46, 100)}% ${neutral ? 22 : 24}%`,
      };
  for (const [name, value] of Object.entries(vars)) {
    root.style.setProperty(name, value);
  }
  return true;
}

export function applyAppearance(settings: Settings | null) {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const theme = settings?.theme ?? "light";
  const prefersDark =
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: dark)").matches;
  const dark = theme === "dark" || (theme === "system" && !!prefersDark);
  root.classList.toggle("dark", dark);

  const accentClasses = [
    "accent-blue",
    "accent-sky",
    "accent-yellow",
    "accent-orange",
    "accent-red",
    "accent-gray",
  ];
  root.classList.remove(...accentClasses);
  const legacy: Record<string, string> = { amber: "yellow", slate: "gray" };
  const rawAccent = settings?.accent ?? "green";
  const accent = legacy[rawAccent] ?? rawAccent;
  if (accent === "custom") {
    applyCustomAccent(settings?.customAccent, dark);
  } else {
    for (const name of CUSTOM_ACCENT_VARS) root.style.removeProperty(name);
    if (accent !== "green" && accentClasses.includes(`accent-${accent}`)) {
      root.classList.add(`accent-${accent}`);
    }
  }

  const scale = settings?.uiScale ?? "normal";
  root.style.fontSize =
    scale === "small" ? "15px" : scale === "large" ? "17px" : "16px";

  root.classList.toggle("reduce-motion", Boolean(settings?.reduceMotion));

  if (settings?.language && i18n.language !== settings.language) {
    void i18n.changeLanguage(settings.language);
  }
}

interface AppStore {
  ready: boolean;
  loading: boolean;
  error: string | null;
  settings: Settings | null;
  accounts: AccountRecord[];
  instances: Instance[];
  groups: string[];
  system: SystemInfo | null;
  selectedInstanceId: string | null;
  lunexGate: "checking" | "required" | "ready";
  lunexAccount: LunexAccount | null;
  lunexGateError: string | null;
  init: () => Promise<void>;
  checkLunexGate: () => Promise<void>;
  completeLunexGate: (account: LunexAccount) => void;
  reload: () => Promise<void>;
  refreshInstances: () => Promise<void>;
  refreshAccounts: () => Promise<void>;
  refreshSettings: () => Promise<void>;
  setSettings: (settings: Settings) => void;
  setAccounts: (accounts: AccountRecord[]) => void;
  patchInstance: (instance: Instance) => void;
  removeInstance: (instanceId: string) => void;
  setSelectedInstance: (instanceId: string | null) => void;
  setActiveAccountLocal: (accountId: string | null) => void;
}

function pickSelected(
  instances: Instance[],
  settings: Settings | null,
  current: string | null,
): string | null {
  const ids = new Set(instances.map((item) => item.id));
  if (current && ids.has(current)) return current;
  const stored = readSelected();
  if (stored && ids.has(stored)) return stored;
  if (settings?.lastInstance && ids.has(settings.lastInstance)) {
    return settings.lastInstance;
  }
  return instances[0]?.id ?? null;
}

export const useAppStore = create<AppStore>()((set, get) => ({
  ready: false,
  loading: false,
  error: null,
  settings: null,
  accounts: [],
  instances: [],
  groups: [],
  system: null,
  selectedInstanceId: null,
  lunexGate: "checking",
  lunexAccount: null,
  lunexGateError: null,

  init: async () => {
    if (get().loading) return;
    set({ loading: true, error: null });
    try {
      const data: Bootstrap = await api.bootstrap();
      const instances = sortInstances(data.instances);
      applyAppearance(data.settings);
      const selected = pickSelected(
        instances,
        data.settings,
        get().selectedInstanceId,
      );
      if (selected) storeSelected(selected);
      set({
        ready: true,
        loading: false,
        settings: data.settings,
        accounts: data.accounts,
        instances,
        groups: data.groups,
        system: data.system,
        selectedInstanceId: selected,
        lunexGate: "checking",
      });
      await get().checkLunexGate();
    } catch (error) {
      set({
        ready: true,
        loading: false,
        error: parseError(error).message,
      });
    }
  },

  checkLunexGate: async () => {
    set({ lunexGate: "checking", lunexGateError: null });
    try {
      const account = await api.lunexGateStatus();
      if (!account) {
        set({ lunexGate: "required", lunexAccount: null });
        return;
      }
      await get().refreshAccounts();
      await get().refreshSettings();
      set({ lunexGate: "ready", lunexAccount: account });
      void api
        .lunexSyncAccounts()
        .then((accounts) => {
          set({ accounts });
          if (!accounts.some((item) => item.kind === "offline" && item.lunexAccountId)) {
            void get().checkLunexGate();
          }
        })
        .catch(() => {});
    } catch (error) {
      set({
        lunexGate: "required",
        lunexAccount: null,
        lunexGateError: parseError(error).message,
      });
    }
  },

  completeLunexGate: (account) => {
    set({ lunexGate: "ready", lunexAccount: account, lunexGateError: null });
    void get().refreshAccounts();
    void get().refreshSettings();
  },

  reload: async () => {
    try {
      const data = await api.bootstrap();
      const instances = sortInstances(data.instances);
      applyAppearance(data.settings);
      set({
        settings: data.settings,
        accounts: data.accounts,
        instances,
        groups: data.groups,
        system: data.system,
        selectedInstanceId: pickSelected(
          instances,
          data.settings,
          get().selectedInstanceId,
        ),
      });
    } catch (error) {
      set({ error: parseError(error).message });
    }
  },

  refreshInstances: async () => {
    try {
      const instances = sortInstances(await api.listInstances());
      set((state) => ({
        instances,
        selectedInstanceId: pickSelected(
          instances,
          state.settings,
          state.selectedInstanceId,
        ),
      }));
    } catch {
    }
  },

  refreshAccounts: async () => {
    try {
      const accounts = await api.listAccounts();
      set({ accounts });
    } catch {
    }
  },

  refreshSettings: async () => {
    try {
      const settings = await api.getSettings();
      applyAppearance(settings);
      set({ settings });
    } catch {
    }
  },

  setSettings: (settings) => {
    applyAppearance(settings);
    set({ settings });
  },

  setAccounts: (accounts) => set({ accounts }),

  patchInstance: (instance) => {
    set((state) => ({
      instances: sortInstances(
        state.instances.some((item) => item.id === instance.id)
          ? state.instances.map((item) =>
              item.id === instance.id ? instance : item,
            )
          : [...state.instances, instance],
      ),
    }));
  },

  removeInstance: (instanceId) => {
    set((state) => {
      const instances = state.instances.filter((item) => item.id !== instanceId);
      return {
        instances,
        selectedInstanceId:
          state.selectedInstanceId === instanceId
            ? (instances[0]?.id ?? null)
            : state.selectedInstanceId,
      };
    });
  },

  setSelectedInstance: (instanceId) => {
    storeSelected(instanceId);
    set({ selectedInstanceId: instanceId });
  },

  setActiveAccountLocal: (accountId) => {
    set((state) => ({
      settings: state.settings
        ? { ...state.settings, activeAccount: accountId }
        : state.settings,
    }));
  },
}));

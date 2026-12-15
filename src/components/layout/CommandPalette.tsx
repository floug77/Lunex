import { useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import type { LucideIcon } from "lucide-react";
import {
  Boxes,
  Compass,
  Heart,
  Home,
  Languages,
  Moon,
  Play,
  Plus,
  RefreshCw,
  Search,
  Settings as SettingsIcon,
  Sun,
  UserRound,
  Users,
} from "lucide-react";
import { toast } from "sonner";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import type { AccountRecord, Instance, Settings } from "@/types";

interface PaletteItem {
  key: string;
  label: string;
  hint?: string;
  icon: LucideIcon;
  group: "action" | "instance" | "account" | "catalog";
  run: () => void | Promise<void>;
}

interface CommandPaletteProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const PAGES = [
  { to: "/", label: "nav.home", icon: Home },
  { to: "/instances", label: "nav.instances", icon: Boxes },
  { to: "/browse", label: "nav.browse", icon: Compass },
  { to: "/favorites", label: "nav.favorites", icon: Heart },
  { to: "/accounts", label: "nav.accounts", icon: Users },
  { to: "/settings", label: "nav.settings", icon: SettingsIcon },
] as const;

export function CommandPalette({ open, onOpenChange }: CommandPaletteProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const instances = useAppStore((state) => state.instances);
  const accounts = useAppStore((state) => state.accounts);
  const settings = useAppStore((state) => state.settings);
  const selectedInstanceId = useAppStore((state) => state.selectedInstanceId);
  const setSettings = useAppStore((state) => state.setSettings);

  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const [mounted, setMounted] = useState(open);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setMounted(true);
      return;
    }
    const timer = setTimeout(() => setMounted(false), 180);
    return () => clearTimeout(timer);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setActiveIndex(0);
    const frame = requestAnimationFrame(() => inputRef.current?.focus());
    return () => cancelAnimationFrame(frame);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onOpenChange(false);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onOpenChange]);

  function close() {
    onOpenChange(false);
  }

  function run(item: PaletteItem) {
    close();
    void Promise.resolve(item.run()).catch((error) => toastError(t, error));
  }

  async function toggleTheme() {
    if (!settings) return;
    const theme = settings.theme === "dark" ? "light" : "dark";
    const saved = await api.saveSettings({ ...settings, theme } as Settings);
    setSettings(saved);
  }

  async function toggleLanguage() {
    if (!settings) return;
    const language = settings.language === "ru" ? "en" : "ru";
    const saved = await api.saveSettings({ ...settings, language } as Settings);
    setSettings(saved);
  }

  async function launchSelected() {
    const id = selectedInstanceId ?? instances[0]?.id;
    if (!id) {
      toast.error(t("instances.noInstances"));
      return;
    }
    await api.launchInstance(id);
  }

  async function checkMods() {
    const id = selectedInstanceId ?? instances[0]?.id;
    if (!id) {
      toast.error(t("instances.noInstances"));
      return;
    }
    const result = await api.checkModUpdates(id);
    if (result.updates.length > 0) {
      toast.message(`${t("detail.mods.updatesFound")}: ${result.updates.length}`);
    } else {
      toast.success(t("detail.mods.noUpdates"));
    }
  }

  const items = useMemo<PaletteItem[]>(() => {
    const actions: PaletteItem[] = [
      {
        key: "create",
        label: t("palette.createInstance"),
        hint: t("palette.createInstanceHint"),
        icon: Plus,
        group: "action",
        run: () => navigate("/instances?create=1"),
      },
      ...PAGES.map((page) => ({
        key: `page-${page.to}`,
        label: t(page.label),
        icon: page.icon,
        group: "action" as const,
        run: () => navigate(page.to),
      })),
      {
        key: "theme",
        label: t("palette.toggleTheme"),
        hint: t("palette.toggleThemeHint"),
        icon: settings?.theme === "dark" ? Sun : Moon,
        group: "action",
        run: toggleTheme,
      },
      {
        key: "language",
        label: t("palette.toggleLanguage"),
        hint: t("palette.toggleLanguageHint"),
        icon: Languages,
        group: "action",
        run: toggleLanguage,
      },
      {
        key: "launch",
        label: t("palette.launch", {
          name:
            instances.find((item) => item.id === selectedInstanceId)?.name ??
            instances[0]?.name ??
            t("instances.noInstances"),
        }),
        icon: Play,
        group: "action",
        run: launchSelected,
      },
      {
        key: "check-mods",
        label: t("palette.checkMods"),
        hint: t("palette.checkModsHint"),
        icon: RefreshCw,
        group: "action",
        run: checkMods,
      },
    ];

    const needle = query.trim().toLowerCase();
    if (!needle) return actions;

    const actionHits = actions.filter((item) =>
      item.label.toLowerCase().includes(needle),
    );

    const instanceHits: PaletteItem[] = instances
      .filter((instance) =>
        `${instance.name} ${instance.gameVersion}`
          .toLowerCase()
          .includes(needle),
      )
      .slice(0, 5)
      .map((instance: Instance) => ({
        key: `instance-${instance.id}`,
        label: instance.name,
        hint: `Minecraft ${instance.gameVersion}`,
        icon: Boxes,
        group: "instance",
        run: () => navigate(`/instances/${instance.id}`),
      }));

    const accountHits: PaletteItem[] = accounts
      .filter((account: AccountRecord) =>
        account.username.toLowerCase().includes(needle),
      )
      .slice(0, 3)
      .map((account) => ({
        key: `account-${account.id}`,
        label: account.username,
        hint:
          account.kind === "microsoft"
            ? t("accounts.microsoft")
            : t("accounts.offline"),
        icon: UserRound,
        group: "account",
        run: () => navigate("/accounts"),
      }));

    return [
      ...actionHits,
      ...instanceHits,
      ...accountHits,
      {
        key: "catalog",
        label: t("top.searchCatalog", { query: query.trim() }),
        icon: Search,
        group: "catalog",
        run: () => navigate(`/browse?q=${encodeURIComponent(query.trim())}`),
      },
    ];
  }, [accounts, instances, navigate, query, selectedInstanceId, settings, t]);

  const safeIndex = items.length > 0 ? Math.min(activeIndex, items.length - 1) : 0;

  useEffect(() => {
    document
      .getElementById(`palette-item-${safeIndex}`)
      ?.scrollIntoView({ block: "nearest" });
  }, [safeIndex]);

  if (!mounted) return null;

  const groupLabel: Record<PaletteItem["group"], string> = {
    action: t("palette.actions"),
    instance: t("instances.title"),
    account: t("accounts.title"),
    catalog: t("palette.results"),
  };

  return (
    <div
      className="md3-fade-overlay fixed inset-0 z-[120] flex items-start justify-center bg-black/40 px-4 pt-[12vh] backdrop-blur-sm"
      data-state={open ? "open" : "closed"}
      onMouseDown={close}
      role="presentation"
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("palette.title")}
        className="md3-fade-window w-full max-w-xl overflow-hidden rounded-[28px] bg-popover shadow-[0_28px_80px_-24px_rgb(16_24_16_/_0.55)] ring-1 ring-outline-variant/60"
        data-state={open ? "open" : "closed"}
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="relative border-b border-outline-variant/50">
          <Search className="pointer-events-none absolute left-5 top-1/2 h-5 w-5 -translate-y-1/2 text-muted-foreground" />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActiveIndex(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                if (items.length > 0) {
                  setActiveIndex((index) => (index + 1) % items.length);
                }
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                if (items.length > 0) {
                  setActiveIndex(
                    (index) => (index - 1 + items.length) % items.length,
                  );
                }
              } else if (event.key === "Enter") {
                event.preventDefault();
                const item = items[safeIndex];
                if (item) run(item);
              }
            }}
            placeholder={t("palette.placeholder")}
            className="h-16 w-full bg-transparent pl-14 pr-24 text-base font-semibold outline-none placeholder:font-medium placeholder:text-muted-foreground"
            autoComplete="off"
            spellCheck={false}
          />
          <kbd className="pointer-events-none absolute right-4 top-1/2 -translate-y-1/2 rounded-full bg-surface-high px-2.5 py-1 text-[11px] font-bold text-muted-foreground">
            Esc
          </kbd>
        </div>

        <div className="max-h-[52vh] overflow-y-auto p-2 scrollbar-none">
          {items.length === 0 ? (
            <p className="px-4 py-8 text-center text-sm text-muted-foreground">
              {t("palette.empty")}
            </p>
          ) : (
            items.map((item, index) => {
              const showGroup = index === 0 || items[index - 1].group !== item.group;
              const selected = index === safeIndex;
              return (
                <div key={item.key}>
                  {showGroup ? (
                    <p className="px-3 pb-1 pt-2 text-[10px] font-bold uppercase tracking-wide text-muted-foreground">
                      {groupLabel[item.group]}
                    </p>
                  ) : null}
                  <button
                    type="button"
                    id={`palette-item-${index}`}
                    onMouseEnter={() => setActiveIndex(index)}
                    onClick={() => run(item)}
                    className={cn(
                      "flex w-full items-center gap-3 rounded-2xl px-3 py-2.5 text-left transition-colors",
                      selected
                        ? "bg-secondary text-secondary-foreground"
                        : "text-foreground hover:bg-surface-high",
                    )}
                  >
                    <span
                      className={cn(
                        "flex h-8 w-8 shrink-0 items-center justify-center rounded-full",
                        selected ? "bg-background/60" : "bg-surface-high",
                      )}
                    >
                      <item.icon className="h-4 w-4" />
                    </span>
                    <span className="min-w-0 flex-1 truncate text-sm font-bold">
                      {item.label}
                    </span>
                    {item.hint ? (
                      <span className="shrink-0 text-[11px] font-semibold opacity-70">
                        {item.hint}
                      </span>
                    ) : null}
                  </button>
                </div>
              );
            })
          )}
        </div>

        <div className="flex items-center gap-3 border-t border-outline-variant/50 px-4 py-2.5 text-[11px] font-semibold text-muted-foreground">
          <span className="flex items-center gap-1">
            <kbd className="rounded bg-surface-high px-1.5 py-0.5">↑</kbd>
            <kbd className="rounded bg-surface-high px-1.5 py-0.5">↓</kbd>
            {t("common.select")}
          </span>
          <span className="flex items-center gap-1">
            <kbd className="rounded bg-surface-high px-1.5 py-0.5">Enter</kbd>
            {t("common.open")}
          </span>
          <span className="ml-auto">{t("palette.hint")}</span>
        </div>
      </div>
    </div>
  );
}

import { useMemo, useState } from "react";
import type { LucideIcon } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import {
  Boxes,
  Check,
  Compass,
  Heart,
  Home,
  Minimize2,
  Plus,
  Search,
  Settings as SettingsIcon,
  UserRound,
  Users,
} from "lucide-react";
import { toast } from "sonner";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { AccountAvatar } from "@/components/common/AccountAvatar";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";

const PAGES = [
  { to: "/", label: "nav.home", icon: Home },
  { to: "/instances", label: "nav.instances", icon: Boxes },
  { to: "/browse", label: "nav.browse", icon: Compass },
  { to: "/favorites", label: "nav.favorites", icon: Heart },
  { to: "/accounts", label: "nav.accounts", icon: Users },
  { to: "/settings", label: "nav.settings", icon: SettingsIcon },
] as const;

interface LauncherHit {
  key: string;
  label: string;
  hint?: string;
  icon: LucideIcon;
  run: () => void;
}

export function TopBar() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const [resultsOpen, setResultsOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(0);
  const accounts = useAppStore((state) => state.accounts);
  const instances = useAppStore((state) => state.instances);
  const settings = useAppStore((state) => state.settings);
  const setActiveAccountLocal = useAppStore((state) => state.setActiveAccountLocal);
  const refreshAccounts = useAppStore((state) => state.refreshAccounts);

  const active = accounts.find((item) => item.id === settings?.activeAccount) ?? null;

  const hits = useMemo<LauncherHit[]>(() => {
    const value = query.trim();
    if (!value) return [];
    const needle = value.toLowerCase();
    const result: LauncherHit[] = [];

    for (const instance of instances) {
      const haystack = `${instance.name} ${instance.gameVersion}`.toLowerCase();
      if (!haystack.includes(needle)) continue;
      result.push({
        key: `instance-${instance.id}`,
        label: instance.name,
        hint: `Minecraft ${instance.gameVersion}`,
        icon: Boxes,
        run: () => navigate(`/instances/${instance.id}`),
      });
      if (result.length >= 5) break;
    }

    if (result.length < 6) {
      for (const page of PAGES) {
        const label = t(page.label);
        if (!label.toLowerCase().includes(needle)) continue;
        result.push({
          key: `page-${page.to}`,
          label,
          hint: t("top.pageHint"),
          icon: page.icon,
          run: () => navigate(page.to),
        });
        if (result.length >= 6) break;
      }
    }

    const account = accounts.find((item) =>
      item.username.toLowerCase().includes(needle),
    );
    if (account && result.length < 7) {
      result.push({
        key: `account-${account.id}`,
        label: account.username,
        hint: t("top.accountHint"),
        icon: UserRound,
        run: () => navigate("/accounts"),
      });
    }

    result.push({
      key: "catalog",
      label: t("top.searchCatalog", { query: value }),
      icon: Search,
      run: () => navigate(`/browse?q=${encodeURIComponent(value)}`),
    });

    return result;
  }, [query, instances, accounts, navigate, t]);

  const safeIndex = hits.length > 0 ? Math.min(activeIndex, hits.length - 1) : 0;

  function closeResults() {
    setResultsOpen(false);
    setQuery("");
    setActiveIndex(0);
  }

  function submitSearch(event: React.FormEvent) {
    event.preventDefault();
    const value = query.trim();
    if (value && resultsOpen && hits.length > 0) {
      hits[safeIndex].run();
      closeResults();
      return;
    }
    navigate(value ? `/browse?q=${encodeURIComponent(value)}` : "/browse");
    closeResults();
  }

  function onSearchKeyDown(event: React.KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Escape") {
      closeResults();
      event.currentTarget.blur();
      return;
    }
    if (hits.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveIndex((index) => (index + 1) % hits.length);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveIndex((index) => (index - 1 + hits.length) % hits.length);
    }
  }

  async function switchAccount(accountId: string) {
    if (accountId === settings?.activeAccount) return;
    try {
      await api.setActiveAccount(accountId);
      setActiveAccountLocal(accountId);
      await refreshAccounts();
    } catch (error) {
      toastError(t, error);
    }
  }

  return (
    <header className="flex shrink-0 items-center gap-3 bg-transparent px-6 pt-6">
      <div
        className="relative w-full"
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
            setResultsOpen(false);
          }
        }}
      >
        <form onSubmit={submitSearch} className="relative w-full">
          <Search className="pointer-events-none absolute left-5 top-1/2 h-5 w-5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActiveIndex(0);
              setResultsOpen(true);
            }}
            onFocus={() => setResultsOpen(true)}
            onKeyDown={onSearchKeyDown}
            placeholder={t("top.searchLauncher")}
            className="h-14 rounded-full bg-surface-high pl-14 pr-20 text-base font-semibold placeholder:font-medium focus-visible:bg-surface-highest"
            role="combobox"
            aria-expanded={resultsOpen && query.trim().length > 0}
            aria-controls="launcher-search-results"
            autoComplete="off"
          />
          {!query ? (
            <kbd className="pointer-events-none absolute right-4 top-1/2 hidden -translate-y-1/2 rounded-full bg-card px-2.5 py-1 text-[11px] font-bold text-muted-foreground sm:block">
              Ctrl K
            </kbd>
          ) : null}
        </form>

        {resultsOpen && query.trim() ? (
          <div
            id="launcher-search-results"
            role="listbox"
            className="md3-rise absolute left-0 right-0 top-[calc(100%+0.5rem)] z-50 overflow-hidden rounded-[24px] bg-popover p-2 shadow-[0_18px_48px_-16px_rgb(16_24_16_/_0.4)] ring-1 ring-outline-variant/60"
          >
            {hits.map((hit, index) => (
              <button
                key={hit.key}
                type="button"
                role="option"
                aria-selected={index === safeIndex}
                onMouseDown={(event) => event.preventDefault()}
                onMouseEnter={() => setActiveIndex(index)}
                onClick={() => {
                  hit.run();
                  closeResults();
                }}
                className={cn(
                  "flex w-full items-center gap-3 rounded-2xl px-3 py-2.5 text-left transition-colors",
                  index === safeIndex
                    ? "bg-secondary text-secondary-foreground"
                    : "text-foreground hover:bg-surface-high",
                )}
              >
                <span
                  className={cn(
                    "flex h-8 w-8 shrink-0 items-center justify-center rounded-full",
                    index === safeIndex
                      ? "bg-background/60"
                      : "bg-surface-high",
                  )}
                >
                  <hit.icon className="h-4 w-4" />
                </span>
                <span className="min-w-0 flex-1 truncate text-sm font-bold">
                  {hit.label}
                </span>
                {hit.hint ? (
                  <span className="shrink-0 text-[11px] font-semibold opacity-70">
                    {hit.hint}
                  </span>
                ) : null}
              </button>
            ))}
          </div>
        ) : null}
      </div>

      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="flex h-14 w-14 shrink-0 items-center justify-center rounded-full bg-card transition-colors hover:bg-surface-high"
            aria-label={t("top.account")}
          >
            <AccountAvatar account={active} className="h-10 w-10 rounded-full" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-64">
          <DropdownMenuLabel>{t("top.account")}</DropdownMenuLabel>
          {accounts.length === 0 ? (
            <DropdownMenuItem onSelect={() => navigate("/accounts")}>
              <Plus className="h-4 w-4" />
              {t("top.addAccount")}
            </DropdownMenuItem>
          ) : (
            accounts.map((account) => (
              <DropdownMenuItem
                key={account.id}
                onSelect={() => void switchAccount(account.id)}
                className="gap-2"
              >
                <AccountAvatar account={account} className="h-6 w-6 rounded-full" />
                <div className="min-w-0 flex-1 leading-tight">
                  <p className="truncate text-sm">{account.username}</p>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {account.kind === "microsoft"
                      ? t("accounts.microsoft")
                      : t("accounts.offline")}
                  </p>
                </div>
                {account.id === active?.id ? (
                  <Check className="h-4 w-4 text-primary" />
                ) : null}
              </DropdownMenuItem>
            ))
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => navigate("/accounts")}>
            <UserRound className="h-4 w-4" />
            {t("top.manageAccounts")}
          </DropdownMenuItem>
          <DropdownMenuItem
            onSelect={() => {
              void invoke("hide_launcher_window").catch(() => undefined);
            }}
          >
            <Minimize2 className="h-4 w-4" />
            {t("top.minimizeToTray")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </header>
  );
}

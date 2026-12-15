import { useState } from "react";
import { NavLink, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import {
  Boxes,
  Compass,
  Download,
  Heart,
  Home,
  Library,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Settings as SettingsIcon,
  Users,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { AccountAvatar } from "@/components/common/AccountAvatar";
import { MediaWidget } from "./MediaWidget";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import { activeJobList, useDownloadsStore } from "@/stores/downloads";

const COLLAPSE_KEY = "lunex.sidebar.collapsed";

const items = [
  { to: "/", label: "nav.home", icon: Home, end: true },
  { to: "/instances", label: "nav.instances", icon: Boxes },
  { to: "/browse", label: "nav.browse", icon: Compass },
  { to: "/library", label: "nav.library", icon: Library },
  { to: "/favorites", label: "nav.favorites", icon: Heart },
  { to: "/accounts", label: "nav.accounts", icon: Users },
  { to: "/settings", label: "nav.settings", icon: SettingsIcon },
];

function readCollapsed(): boolean {
  try {
    return localStorage.getItem(COLLAPSE_KEY) === "1";
  } catch {
    return false;
  }
}

export function Sidebar() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const accounts = useAppStore((state) => state.accounts);
  const instances = useAppStore((state) => state.instances);
  const settings = useAppStore((state) => state.settings);
  const active = accounts.find((item) => item.id === settings?.activeAccount) ?? null;
  const [collapsed, setCollapsed] = useState(readCollapsed);

  function toggleCollapsed() {
    setCollapsed((current) => {
      const next = !current;
      try {
        localStorage.setItem(COLLAPSE_KEY, next ? "1" : "0");
      } catch {
      }
      return next;
    });
  }

  return (
    <aside
      className={cn(
        "md3-sidebar flex h-full shrink-0 flex-col bg-sidebar pb-5 pt-6",
        collapsed ? "w-[84px] items-center px-2" : "w-[252px] px-4",
      )}
    >
      <div
        className={cn(
          "flex items-center gap-3 pb-6",
          collapsed ? "flex-col px-0" : "px-2",
        )}
      >
        <img
          src="/logo.svg"
          alt="Lunex"
          className="h-11 w-11 shrink-0 rounded-2xl shadow-sm"
        />
        {collapsed ? null : (
          <div className="min-w-0 flex-1 leading-tight">
            <p className="text-lg font-extrabold tracking-tight">{t("app.name")}</p>
            <p className="truncate text-[11px] font-semibold text-muted-foreground">
              {t("app.tagline")}
            </p>
          </div>
        )}
        <Button
          variant="ghost"
          size="icon-sm"
          className="shrink-0 text-muted-foreground"
          onClick={toggleCollapsed}
          title={collapsed ? t("nav.expand") : t("nav.collapse")}
        >
          {collapsed ? (
            <PanelLeftOpen className="h-4 w-4" />
          ) : (
            <PanelLeftClose className="h-4 w-4" />
          )}
        </Button>
      </div>

      <Button
        variant="secondary"
        size="lg"
        className={cn(
          "mb-5 h-14 rounded-2xl text-[15px] font-extrabold",
          collapsed ? "w-14 justify-center px-0" : "w-full justify-start gap-3 px-5",
        )}
        onClick={() => navigate("/instances?create=1")}
        title={t("instances.create")}
      >
        <Plus className="h-5 w-5" strokeWidth={2.6} />
        {collapsed ? null : t("instances.create")}
      </Button>

      <nav className={cn("flex flex-1 flex-col gap-1", collapsed && "w-full items-center")}>
        {items.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            end={item.end}
            title={collapsed ? t(item.label) : undefined}
            className={({ isActive }) =>
              cn(
                "group flex items-center gap-3 text-sm font-bold text-muted-foreground transition-[background-color,color,transform] duration-300 ease-out hover:bg-surface-high hover:text-foreground",
                collapsed
                  ? "h-12 w-12 justify-center rounded-2xl"
                  : "rounded-full px-4 py-3 hover:translate-x-0.5",
                isActive &&
                  "bg-secondary text-secondary-foreground hover:bg-secondary hover:text-secondary-foreground",
              )
            }
          >
            <item.icon className="h-5 w-5 shrink-0 transition-transform duration-300 ease-out group-hover:scale-105" />
            {collapsed ? null : <span>{t(item.label)}</span>}
            {!collapsed && item.to === "/instances" && instances.length > 0 ? (
              <span className="ml-auto rounded-full bg-card/80 px-2 py-0.5 text-[10px] font-extrabold text-muted-foreground">
                {instances.length}
              </span>
            ) : null}
          </NavLink>
        ))}
      </nav>

      <div className={cn("mt-4 space-y-3", collapsed ? "w-full" : "")}>
        {!collapsed && settings?.musicWidgetPosition !== "corner" ? (
          <MediaWidget />
        ) : null}

        {collapsed ? (
          <DownloadsBadge />
        ) : (
          <DownloadsCard />
        )}

        <NavLink
          to="/accounts"
          title={active ? active.username : t("top.noAccount")}
          className={cn(
            "flex items-center rounded-2xl bg-card transition-colors duration-200 ease-out hover:bg-surface-high",
            collapsed ? "justify-center p-2" : "gap-3 p-2.5",
          )}
        >
          <AccountAvatar account={active} className="h-10 w-10 rounded-full" />
          {collapsed ? null : (
            <div className="min-w-0 leading-tight">
              <p className="truncate text-sm font-bold">
                {active ? active.username : t("top.noAccount")}
              </p>
              <p className="truncate text-[11px] font-semibold text-muted-foreground">
                {active
                  ? active.kind === "microsoft"
                    ? t("accounts.microsoft")
                    : t("accounts.offline")
                  : t("top.addAccount")}
              </p>
            </div>
          )}
        </NavLink>
      </div>
    </aside>
  );
}

function DownloadsBadge() {
  const { t } = useTranslation();
  const jobsMap = useDownloadsStore((state) => state.jobs);
  const tasksMap = useDownloadsStore((state) => state.tasks);
  const toggle = useDownloadsStore((state) => state.toggle);
  const count =
    activeJobList(jobsMap).length + Object.values(tasksMap).length;
  return (
    <button
      type="button"
      onClick={toggle}
      className="relative mx-auto flex h-11 w-11 items-center justify-center rounded-2xl bg-card text-muted-foreground transition-colors duration-200 ease-out hover:bg-surface-high hover:text-foreground"
      title={t("top.downloads")}
    >
      <Download className="h-4 w-4" />
      {count > 0 ? (
        <span className="absolute -right-0.5 -top-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[9px] font-extrabold text-primary-foreground">
          {count}
        </span>
      ) : null}
    </button>
  );
}

function DownloadsCard() {
  const { t } = useTranslation();
  const jobsMap = useDownloadsStore((state) => state.jobs);
  const tasksMap = useDownloadsStore((state) => state.tasks);
  const toggle = useDownloadsStore((state) => state.toggle);

  const jobs = activeJobList(jobsMap);
  const tasks = Object.values(tasksMap);
  const count = jobs.length + tasks.length;

  const firstJob = jobs[0];
  const firstTask = tasks[0];
  const percent = firstJob
    ? firstJob.bytesTotal > 0
      ? Math.min(100, Math.round((firstJob.bytesDone / firstJob.bytesTotal) * 100))
      : firstJob.totalFiles > 0
        ? Math.min(
            100,
            Math.round((firstJob.completedFiles / firstJob.totalFiles) * 100),
          )
        : 0
    : firstTask
      ? Math.round((firstTask.progress ?? 0) * 100)
      : 0;

  return (
    <button
      type="button"
      onClick={toggle}
      className="w-full rounded-2xl bg-card p-3 text-left transition-colors duration-200 ease-out hover:bg-surface-high"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="flex items-center gap-1.5 text-xs font-extrabold">
          <Download className="h-3.5 w-3.5" />
          {t("top.downloads")}
        </span>
        <span className="text-[11px] font-semibold text-muted-foreground">
          {count > 0
            ? `${count} ${t("downloads.activeShort")}`
            : t("downloads.idle")}
        </span>
      </div>
      <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-surface-high">
        <div
          className={cn(
            "h-full rounded-full bg-primary transition-[width] duration-500 ease-out",
            count > 0 && "md3-progress-fill",
          )}
          style={{ width: `${count > 0 ? Math.max(6, percent) : 0}%` }}
        />
      </div>
      <p className="mt-1.5 truncate text-[11px] font-medium text-muted-foreground">
        {firstJob?.label ?? firstTask?.title ?? t("downloads.idleDesc")}
      </p>
    </button>
  );
}

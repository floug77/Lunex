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
import { localizeJobLabel, localizeTaskTitle } from "@/lib/backendText";
import { beginLayoutGlide } from "@/lib/layoutMotion";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import { activeJobList, useDownloadsStore } from "@/stores/downloads";
import { useMediaStore } from "@/stores/media";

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
  const musicActive = useMediaStore((state) => state.snapshot.active);
  const showMedia = Boolean(
    settings?.musicIntegration &&
      settings.musicWidgetPosition !== "corner" &&
      settings.musicWidgetPosition !== "off" &&
      musicActive,
  );

  function toggleCollapsed() {
    beginLayoutGlide();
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
      data-collapsed={collapsed ? "true" : "false"}
      className="md3-sidebar flex h-full shrink-0 flex-col bg-sidebar"
    >
      <div className="md3-sidebar-header">
        <img
          src="/logo.svg"
          alt="Lunex"
          className="md3-sidebar-logo h-11 w-11 shrink-0 rounded-2xl shadow-sm"
        />
        <div className="md3-sidebar-brand leading-tight" aria-hidden={collapsed}>
          <p className="truncate text-lg font-extrabold tracking-tight">{t("app.name")}</p>
          <p className="truncate text-[11px] font-semibold text-muted-foreground">
            {t("app.tagline")}
          </p>
        </div>
        <Button
          variant="ghost"
          size="icon-sm"
          className="md3-sidebar-toggle text-muted-foreground"
          onClick={toggleCollapsed}
          title={collapsed ? t("nav.expand") : t("nav.collapse")}
          aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}
          aria-expanded={!collapsed}
        >
          <span className="md3-sidebar-toggle-icon" aria-hidden>
            <PanelLeftClose className="md3-sidebar-toggle-close h-4 w-4" />
            <PanelLeftOpen className="md3-sidebar-toggle-open h-4 w-4" />
          </span>
        </Button>
      </div>

      <Button
        variant="secondary"
        size="lg"
        className="md3-sidebar-create mb-5"
        onClick={() => navigate("/instances?create=1")}
        title={t("instances.create")}
        aria-label={t("instances.create")}
      >
        <Plus strokeWidth={2.6} />
        <span className="md3-sidebar-label" aria-hidden={collapsed}>
          <span className="md3-sidebar-label-inner">
            <span className="truncate">{t("instances.create")}</span>
          </span>
        </span>
      </Button>

      <nav className="md3-sidebar-nav">
        {items.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            end={item.end}
            title={collapsed ? t(item.label) : undefined}
            aria-label={collapsed ? t(item.label) : undefined}
            className={({ isActive }) =>
              cn(
                "md3-sidebar-item group text-sm font-bold text-muted-foreground transition-colors duration-200 hover:bg-surface-high hover:text-foreground",
                isActive &&
                  "bg-secondary text-secondary-foreground hover:bg-secondary hover:text-secondary-foreground",
              )
            }
          >
            <item.icon className="h-5 w-5 shrink-0 transition-transform duration-300 ease-out group-hover:scale-105" />
            <span
              className="md3-sidebar-label"
              aria-hidden={collapsed}
            >
              <span className="md3-sidebar-label-inner">
                <span className="truncate">{t(item.label)}</span>
                {item.to === "/instances" && instances.length > 0 ? (
                  <span className="ml-auto rounded-full bg-card/80 px-2 py-0.5 text-[10px] font-extrabold text-muted-foreground">
                    {instances.length}
                  </span>
                ) : null}
              </span>
            </span>
          </NavLink>
        ))}
      </nav>

      <div className="md3-sidebar-footer">
        {showMedia ? (
          <div className="md3-sidebar-media" aria-hidden={collapsed}>
            <div className="md3-sidebar-media-inner">
              <MediaWidget />
            </div>
          </div>
        ) : null}

        <DownloadsCard collapsed={collapsed} />

        <NavLink
          to="/accounts"
          title={active ? active.username : t("top.noAccount")}
          aria-label={
            collapsed
              ? active
                ? active.username
                : t("top.noAccount")
              : undefined
          }
          className="md3-sidebar-account bg-card transition-colors duration-200 hover:bg-surface-high"
        >
          <AccountAvatar account={active} className="h-10 w-10 shrink-0 rounded-full" />
          <span className="md3-sidebar-label" aria-hidden={collapsed}>
            <span className="md3-sidebar-label-inner leading-tight">
              <span className="block w-full truncate text-sm font-bold">
                {active ? active.username : t("top.noAccount")}
              </span>
              <span className="block w-full truncate text-[11px] font-semibold text-muted-foreground">
                {active
                  ? active.kind === "microsoft"
                    ? t("accounts.microsoft")
                    : t("accounts.offline")
                  : t("top.addAccount")}
              </span>
            </span>
          </span>
        </NavLink>
      </div>
    </aside>
  );
}

function DownloadsCard({ collapsed }: { collapsed: boolean }) {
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

  const summary =
    count > 0
      ? `${count} ${t("downloads.activeShort")}`
      : t("downloads.idle");
  const detail = firstJob
    ? localizeJobLabel(t, firstJob.label)
    : firstTask
      ? localizeTaskTitle(t, firstTask.title)
      : t("downloads.idleDesc");

  return (
    <button
      type="button"
      onClick={toggle}
      title={t("top.downloads")}
      aria-label={collapsed ? t("top.downloads") : undefined}
      className="md3-sidebar-downloads bg-card text-left transition-colors duration-200 ease-out hover:bg-surface-high"
    >
      <span className="flex w-full items-center">
        <Download className="h-5 w-5 shrink-0" />
        <span className="md3-sidebar-label" aria-hidden={collapsed}>
          <span className="md3-sidebar-label-inner justify-between gap-2">
            <span className="text-xs font-extrabold">{t("top.downloads")}</span>
            <span className="text-[11px] font-semibold text-muted-foreground">
              {summary}
            </span>
          </span>
        </span>
      </span>
      <span className="md3-sidebar-downloads-extra">
        <span className="md3-sidebar-downloads-extra-inner block">
          <span className="mt-2 block h-1.5 overflow-hidden rounded-full bg-surface-high">
            <span
              className={cn(
                "block h-full rounded-full bg-primary transition-[width] duration-500 ease-out",
                count > 0 && "md3-progress-fill",
              )}
              style={{ width: `${count > 0 ? Math.max(6, percent) : 0}%` }}
            />
          </span>
          <span className="mt-1.5 block truncate text-[11px] font-medium text-muted-foreground">
            {detail}
          </span>
        </span>
      </span>
      {count > 0 ? (
        <span className="md3-sidebar-downloads-badge flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[9px] font-extrabold text-primary-foreground">
          {count}
        </span>
      ) : null}
    </button>
  );
}

import { NavLink, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import {
  Boxes,
  Compass,
  Download,
  Heart,
  Home,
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

const items = [
  { to: "/", label: "nav.home", icon: Home, end: true },
  { to: "/instances", label: "nav.instances", icon: Boxes },
  { to: "/browse", label: "nav.browse", icon: Compass },
  { to: "/favorites", label: "nav.favorites", icon: Heart },
  { to: "/accounts", label: "nav.accounts", icon: Users },
  { to: "/settings", label: "nav.settings", icon: SettingsIcon },
];

export function Sidebar() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const accounts = useAppStore((state) => state.accounts);
  const instances = useAppStore((state) => state.instances);
  const settings = useAppStore((state) => state.settings);
  const active = accounts.find((item) => item.id === settings?.activeAccount) ?? null;

  return (
    <aside className="flex h-full w-[252px] shrink-0 flex-col bg-sidebar px-4 pb-5 pt-6">
      <div className="flex items-center gap-3 px-2 pb-6">
        <img
          src="/logo.svg"
          alt="Lunex"
          className="h-11 w-11 shrink-0 rounded-2xl shadow-sm"
        />
        <div className="min-w-0 leading-tight">
          <p className="text-lg font-extrabold tracking-tight">{t("app.name")}</p>
          <p className="truncate text-[11px] font-semibold text-muted-foreground">
            {t("app.tagline")}
          </p>
        </div>
      </div>

      <Button
        variant="secondary"
        size="lg"
        className="mb-5 h-14 w-full justify-start gap-3 rounded-2xl px-5 text-[15px] font-extrabold"
        onClick={() => navigate("/instances?create=1")}
      >
        <Plus className="h-5 w-5" strokeWidth={2.6} />
        {t("instances.create")}
      </Button>

      <nav className="flex flex-1 flex-col gap-1">
        {items.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            end={item.end}
            className={({ isActive }) =>
              cn(
                "group flex items-center gap-3 rounded-full px-4 py-3 text-sm font-bold text-muted-foreground transition-all duration-200 hover:translate-x-0.5 hover:bg-surface-high hover:text-foreground",
                isActive &&
                  "bg-secondary text-secondary-foreground hover:bg-secondary hover:text-secondary-foreground",
              )
            }
          >
            <item.icon className="h-5 w-5 transition-transform duration-200 group-hover:scale-110" />
            <span>{t(item.label)}</span>
            {item.to === "/instances" && instances.length > 0 ? (
              <span className="ml-auto rounded-full bg-card/80 px-2 py-0.5 text-[10px] font-extrabold text-muted-foreground">
                {instances.length}
              </span>
            ) : null}
          </NavLink>
        ))}
      </nav>

      <div className="mt-4 space-y-3">
        {settings?.musicWidgetPosition !== "corner" ? <MediaWidget /> : null}

        <DownloadsCard />

        <NavLink
          to="/accounts"
          className="flex items-center gap-3 rounded-2xl bg-card p-2.5 transition-colors hover:bg-surface-high"
        >
          <AccountAvatar account={active} className="h-10 w-10 rounded-full" />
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
        </NavLink>
      </div>
    </aside>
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
      className="w-full rounded-2xl bg-card p-3 text-left transition-colors hover:bg-surface-high"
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
            "h-full rounded-full bg-primary transition-all duration-300",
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

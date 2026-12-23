import { useEffect, useState } from "react";
import { useNavigate, useParams, useSearchParams } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { save } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  FolderOpen,
  MoreHorizontal,
  Package,
  Play,
  ShieldCheck,
  Square,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Segmented } from "@/components/ui/segmented";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { SmoothHeight } from "@/components/common/SmoothHeight";
import { EmptyState } from "@/components/common/EmptyState";
import { InstanceIcon } from "@/components/common/InstanceIcon";
import { OverviewTab } from "@/components/instance/OverviewTab";
import { ModsTab } from "@/components/instance/ModsTab";
import { PacksTab } from "@/components/instance/PacksTab";
import { WorldsTab } from "@/components/instance/WorldsTab";
import { OptionsTab } from "@/components/instance/OptionsTab";
import { ServersTab } from "@/components/instance/ServersTab";
import { ScreenshotsTab } from "@/components/instance/ScreenshotsTab";
import { LogsTab } from "@/components/instance/LogsTab";
import { InstanceSettingsTab } from "@/components/instance/InstanceSettingsTab";
import { api, isTauri } from "@/lib/api";
import { toastError } from "@/lib/errors";
import {
  formatPlaytime,
  loaderLabel,
  relativeTime,
} from "@/lib/format";
import { useAppStore } from "@/stores/app";
import { useGameStore } from "@/stores/game";
import type { ModAnalysis } from "@/types";

const TABS = [
  "overview",
  "mods",
  "resourcepacks",
  "shaders",
  "datapacks",
  "worlds",
  "options",
  "servers",
  "screenshots",
  "logs",
  "settings",
] as const;

type TabValue = (typeof TABS)[number];

export default function InstanceDetail() {
  const { t } = useTranslation();
  const { id } = useParams();
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const instances = useAppStore((state) => state.instances);
  const removeInstance = useAppStore((state) => state.removeInstance);
  const running = useGameStore((state) => state.running);
  const runningId = useGameStore((state) => state.instanceId);

  const instance = instances.find((item) => item.id === id) ?? null;
  const [tab, setTab] = useState<TabValue>(() => {
    const value = searchParams.get("tab");
    return (TABS as readonly string[]).includes(value ?? "")
      ? (value as TabValue)
      : "overview";
  });
  const [launching, setLaunching] = useState(false);
  const [preflight, setPreflight] = useState<ModAnalysis | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    const value = searchParams.get("tab");
    if (value && (TABS as readonly string[]).includes(value) && value !== tab) {
      setTab(value as TabValue);
    }
  }, [searchParams]);

  if (!instance) {
    return (
      <div className="mx-auto w-full max-w-4xl p-6">
        <EmptyState
          icon={FolderOpen}
          title={t("errors.not_found")}
          action={
            <Button variant="outline" onClick={() => navigate("/instances")}>
              <ArrowLeft className="h-4 w-4" />
              {t("common.back")}
            </Button>
          }
        />
      </div>
    );
  }

  const isRunning = running && runningId === instance.id;
  const activeInstance = instance;

  function changeTab(value: string) {
    setTab(value as TabValue);
    const next = new URLSearchParams(searchParams);
    if (value === "overview") next.delete("tab");
    else next.set("tab", value);
    setSearchParams(next, { replace: true });
  }

  async function play(force = false, safeMode = false) {
    setLaunching(true);
    try {
      if (!force && !safeMode) {
        const analysis = await api.analyzeMods(activeInstance.id).catch(() => null);
        if (
          analysis &&
          (analysis.conflicts.length > 0 || analysis.missing.length > 0)
        ) {
          setPreflight(analysis);
          return;
        }
      }
      await api.launchInstance(activeInstance.id, undefined, safeMode);
    } catch (error) {
      toastError(t, error);
    } finally {
      setLaunching(false);
    }
  }

  function launchAnyway() {
    setPreflight(null);
    void play(true);
  }

  async function stop() {
    try {
      await api.stopGame();
    } catch (error) {
      toastError(t, error);
    }
  }

  async function remove() {
    setDeleting(true);
    try {
      await api.deleteInstance(activeInstance.id);
      removeInstance(activeInstance.id);
      toast.success(t("instances.deleted"));
      navigate("/instances");
    } catch (error) {
      toastError(t, error);
    } finally {
      setDeleting(false);
    }
  }

  async function exportPack() {
    if (!isTauri()) return;
    try {
      const destination = await save({
        defaultPath: `${activeInstance.name.replace(/[\\/:*?"<>|]/g, "_")}.mrpack`,
        filters: [{ name: "Modrinth modpack", extensions: ["mrpack"] }],
      });
      if (!destination) return;
      await api.exportModpack(activeInstance.id, "mrpack", destination);
      toast.success(t("detail.settings.exported"));
    } catch (error) {
      toastError(t, error);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-5 px-6 pb-10 pt-5">
      <div className="flex items-center gap-2">
        <Button variant="ghost" size="sm" onClick={() => navigate("/instances")}>
          <ArrowLeft className="h-4 w-4" />
          {t("nav.instances")}
        </Button>
      </div>

      <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
        <InstanceIcon instance={instance} className="h-16 w-16" iconClassName="h-7 w-7" />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="truncate text-3xl font-extrabold tracking-tight">
              {instance.name}
            </h1>
            <Badge variant="secondary">{instance.gameVersion}</Badge>
            <Badge variant="outline">{loaderLabel(instance.loader.type)}</Badge>
            {instance.group ? <Badge variant="outline">{instance.group}</Badge> : null}
          </div>
          <div className="mt-1 flex flex-wrap gap-x-4 gap-y-0.5 text-xs text-muted-foreground">
            <span>
              {t("detail.playtime")}: {formatPlaytime(instance.playTimeSecs)}
            </span>
            <span>
              {t("detail.lastPlayed")}:{" "}
              {instance.lastPlayed ? relativeTime(instance.lastPlayed) : t("common.never")}
            </span>
            <span>
              {t("detail.created")}: {relativeTime(instance.createdAt)}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {isRunning ? (
            <Button
              variant="outline"
              className="border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive"
              onClick={() => void stop()}
            >
              <Square className="h-4 w-4" />
              {t("common.stop")}
            </Button>
          ) : (
            <Button loading={launching} disabled={running} onClick={() => void play()}>
              <Play className="h-4 w-4" />
              {t("common.play")}
            </Button>
          )}

          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="icon">
                <MoreHorizontal className="h-4 w-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <DropdownMenuItem
                onSelect={() =>
                  void api
                    .openInstanceFolder(instance.id)
                    .catch((error) => toastError(t, error))
                }
              >
                <FolderOpen />
                {t("detail.openFolder")}
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => void exportPack()}>
                <Package />
                {t("detail.export")}
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => void play(true, true)} disabled={running}>
                <ShieldCheck />
                {t("home.safeLaunch")}
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => navigate(`/browse?instance=${instance.id}`)}>
                <Package />
                {t("browse.title")}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem destructive onSelect={() => setDeleteOpen(true)}>
                <Trash2 />
                {t("detail.delete")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>

      <Segmented
        value={tab}
        onChange={changeTab}
        size="sm"
        fill={false}
        className="w-full"
        options={TABS.map((value) => ({
          value,
          label: t(`detail.tab.${value}`),
        }))}
      />

      <SmoothHeight className="mt-4">
        <div
          key={tab}
          className="md3-soft-in"
        >
          {tab === "overview" ? (
            <OverviewTab instance={instance} onChangeTab={changeTab} />
          ) : null}
          {tab === "mods" ? <ModsTab instance={instance} /> : null}
          {tab === "resourcepacks" ? (
            <PacksTab instance={instance} kind="resourcepack" />
          ) : null}
          {tab === "shaders" ? <PacksTab instance={instance} kind="shader" /> : null}
          {tab === "datapacks" ? (
            <PacksTab instance={instance} kind="datapack" />
          ) : null}
          {tab === "worlds" ? <WorldsTab instance={instance} /> : null}
          {tab === "options" ? <OptionsTab instance={instance} /> : null}
          {tab === "servers" ? <ServersTab instance={instance} /> : null}
          {tab === "screenshots" ? <ScreenshotsTab instance={instance} /> : null}
          {tab === "logs" ? <LogsTab instance={instance} /> : null}
          {tab === "settings" ? (
            <InstanceSettingsTab
              instance={instance}
              onDeleted={() => navigate("/instances")}
            />
          ) : null}
        </div>
      </SmoothHeight>

      <ConfirmDialog
        open={deleteOpen}
        onOpenChange={setDeleteOpen}
        title={t("instances.deleteTitle")}
        description={t("instances.deleteDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={deleting}
        onConfirm={() => void remove()}
      />

      <ConfirmDialog
        open={!!preflight}
        onOpenChange={(openState) => !openState && setPreflight(null)}
        title={t("instances.preflightTitle")}
        description={
          preflight ? (
            <div className="space-y-2 text-xs">
              <p>{t("instances.preflightDesc")}</p>
              {preflight.conflicts.length > 0 ? (
                <div>
                  <p className="font-semibold text-foreground">
                    {t("detail.mods.conflicts", { count: preflight.conflicts.length })}
                  </p>
                  <ul className="mt-1 space-y-0.5">
                    {preflight.conflicts.slice(0, 5).map((issue) => (
                      <li key={`${issue.fileName}-${issue.reason}`} className="truncate">
                        {issue.title} — {issue.detail}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              {preflight.missing.length > 0 ? (
                <div>
                  <p className="font-semibold text-foreground">
                    {t("instances.preflightMissing", { count: preflight.missing.length })}
                  </p>
                  <ul className="mt-1 space-y-0.5">
                    {preflight.missing.slice(0, 5).map((issue) => (
                      <li key={`${issue.fileName}-${issue.detail}`} className="truncate">
                        {issue.title} → {issue.detail}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
            </div>
          ) : null
        }
        confirmLabel={t("instances.launchAnyway")}
        cancelLabel={t("common.cancel")}
        loading={launching}
        onConfirm={launchAnyway}
      />
    </div>
  );
}

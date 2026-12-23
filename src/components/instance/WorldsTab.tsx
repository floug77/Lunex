import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  ChartColumn,
  Circle,
  CircleCheck,
  Clock3,
  Copy,
  Download,
  FolderOpen,
  FolderPen,
  Globe2,
  HardDriveDownload,
  ImagePlus,
  MoreHorizontal,
  Pencil,
  RotateCcw,
  Save,
  Trash2,
  Upload,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { EmptyState } from "@/components/common/EmptyState";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { api, isTauri } from "@/lib/api";
import { errorText, toastError } from "@/lib/errors";
import {
  formatBytes,
  formatDate,
  formatNumber,
  formatPlaytime,
} from "@/lib/format";
import { clamp } from "@/lib/utils";
import { clearImageCache, useImageSrc } from "@/lib/useImage";
import { useAppStore } from "@/stores/app";
import { useGameStore } from "@/stores/game";
import type { Instance, WorldBackup, WorldEntry, WorldStats } from "@/types";

const GAME_MODES = ["survival", "creative", "adventure", "spectator"] as const;
const DIFFICULTIES = ["peaceful", "easy", "normal", "hard"] as const;

function modeLabel(t: ReturnType<typeof useTranslation>["t"], mode?: string | null) {
  switch ((mode ?? "").toLowerCase()) {
    case "creative":
      return t("detail.worlds.modeCreative");
    case "adventure":
      return t("detail.worlds.modeAdventure");
    case "spectator":
      return t("detail.worlds.modeSpectator");
    case "survival":
      return t("detail.worlds.modeSurvival");
    default:
      return mode ?? "—";
  }
}

function difficultyLabel(
  t: ReturnType<typeof useTranslation>["t"],
  difficulty?: string | null,
) {
  switch ((difficulty ?? "").toLowerCase()) {
    case "peaceful":
      return t("detail.worlds.difficultyPeaceful");
    case "easy":
      return t("detail.worlds.difficultyEasy");
    case "normal":
      return t("detail.worlds.difficultyNormal");
    case "hard":
      return t("detail.worlds.difficultyHard");
    default:
      return difficulty ?? "—";
  }
}

function WorldIcon({ world }: { world: WorldEntry }) {
  const src = useImageSrc(world.icon);
  return (
    <div className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-muted">
      {src ? (
        <img src={src} alt="" className="h-full w-full object-cover" />
      ) : (
        <Globe2 className="h-4 w-4 text-muted-foreground" />
      )}
    </div>
  );
}

function ScreenshotOption({
  path,
  name,
  disabled,
  onSelect,
}: {
  path: string;
  name: string;
  disabled: boolean;
  onSelect: () => void;
}) {
  const src = useImageSrc(path);
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onSelect}
      className="group overflow-hidden rounded-xl border border-border/70 bg-muted text-left disabled:pointer-events-none disabled:opacity-50"
    >
      <div className="aspect-video overflow-hidden">
        {src ? (
          <img
            src={src}
            alt={name}
            className="h-full w-full object-cover transition-transform duration-300 ease-out group-hover:scale-[1.03]"
          />
        ) : (
          <div className="flex h-full items-center justify-center">
            <Globe2 className="h-5 w-5 text-muted-foreground" />
          </div>
        )}
      </div>
      <p className="truncate px-2 py-1 text-[10px] text-muted-foreground">
        {name}
      </p>
    </button>
  );
}

function StatTile({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-2xl bg-muted/40 p-3">
      <p className="text-[11px] font-medium text-muted-foreground">{label}</p>
      <p className="mt-0.5 text-base font-extrabold">{value}</p>
    </div>
  );
}

function TopBars({
  title,
  entries,
}: {
  title: string;
  entries: { id: string; name: string; count: number }[];
}) {
  if (entries.length === 0) return null;
  const max = entries[0]?.count || 1;
  return (
    <div className="space-y-2">
      <p className="text-xs font-semibold">{title}</p>
      <div className="space-y-2">
        {entries.map((entry) => (
          <div key={entry.id} className="space-y-1">
            <div className="flex items-center justify-between gap-2 text-[11px]">
              <span className="truncate text-muted-foreground">{entry.name}</span>
              <span className="shrink-0 font-medium">{formatNumber(entry.count)}</span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-surface-high">
              <div
                className="h-full rounded-full bg-primary"
                style={{
                  width: `${Math.max(4, Math.round((entry.count / max) * 100))}%`,
                }}
              />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function WorldDetailsPanel({
  instanceId,
  world,
}: {
  instanceId: string;
  world: WorldEntry;
}) {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<"all" | "done" | "todo">("all");

  const details = useQuery({
    queryKey: ["world-details", instanceId, world.folder],
    queryFn: () => api.getWorldDetails(instanceId, world.folder),
  });

  if (details.isPending) {
    return <p className="text-sm text-muted-foreground">{t("common.loading")}</p>;
  }
  if (details.isError || !details.data) {
    return (
      <p className="text-sm text-destructive">
        {errorText(t, details.error)}
      </p>
    );
  }

  const data = details.data;
  const stats: WorldStats = data.stats;
  const distance =
    stats.distanceMeters >= 1000
      ? `${(stats.distanceMeters / 1000).toFixed(2)} ${t("detail.worlds.kilometers")}`
      : `${Math.round(stats.distanceMeters)} ${t("detail.worlds.meters")}`;
  const needle = search.trim().toLowerCase();
  const advancements = data.advancements.filter((item) => {
    if (filter === "done" && !item.done) return false;
    if (filter === "todo" && item.done) return false;
    if (!needle) return true;
    return (
      item.title.toLowerCase().includes(needle) ||
      item.id.toLowerCase().includes(needle) ||
      item.category.toLowerCase().includes(needle)
    );
  });
  const percent = data.advancementTotal
    ? (data.advancementCompleted / data.advancementTotal) * 100
    : 0;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap gap-x-3 gap-y-1 text-[11px] text-muted-foreground">
        <span>{t("detail.worlds.gameMode")}: {modeLabel(t, world.gameMode)}</span>
        <span>
          {t("detail.worlds.difficulty")}: {difficultyLabel(t, world.difficulty)}
        </span>
        {world.version ? (
          <span>{t("detail.worlds.version")}: {world.version}</span>
        ) : null}
        {world.seed ? (
          <span className="truncate">
            {t("detail.worlds.seed")}: {world.seed}
          </span>
        ) : null}
        <span>{t("detail.worlds.size")}: {formatBytes(world.size)}</span>
      </div>

      {!stats.hasStats ? (
        <p className="rounded-2xl bg-muted/40 p-3 text-xs text-muted-foreground">
          {t("detail.worlds.statsEmpty")}
        </p>
      ) : (
        <>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
            <StatTile
              label={t("detail.worlds.blocksMined")}
              value={formatNumber(stats.blocksMined)}
            />
            <StatTile
              label={t("detail.worlds.mobsKilled")}
              value={formatNumber(stats.mobsKilled)}
            />
            <StatTile
              label={t("detail.worlds.deaths")}
              value={formatNumber(stats.deaths)}
            />
            <StatTile label={t("detail.worlds.distance")} value={distance} />
            <StatTile
              label={t("detail.worlds.playTime")}
              value={formatPlaytime(stats.playTimeSeconds)}
            />
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <TopBars title={t("detail.worlds.topMined")} entries={stats.topMined} />
            <TopBars title={t("detail.worlds.topKilled")} entries={stats.topKilled} />
          </div>
        </>
      )}

      <div className="space-y-3 rounded-2xl bg-muted/30 p-3">
        <div className="flex items-center justify-between gap-2">
          <p className="text-xs font-semibold">{t("detail.worlds.advancements")}</p>
          <span className="text-[11px] text-muted-foreground">
            {data.advancementCompleted} / {data.advancementTotal}
          </span>
        </div>
        <Progress value={clamp(percent, 0, 100)} />
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
          <Input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("detail.worlds.advancementsSearch")}
            className="h-9 flex-1 text-xs"
          />
          <Segmented
            value={filter}
            onChange={(value) => setFilter(value as "all" | "done" | "todo")}
            size="sm"
            className="shrink-0"
            options={[
              { value: "all", label: t("detail.worlds.advancementsAll") },
              { value: "done", label: t("detail.worlds.advancementsDone") },
              { value: "todo", label: t("detail.worlds.advancementsNotDone") },
            ]}
          />
        </div>
        <div className="max-h-64 space-y-1 overflow-y-auto">
          {advancements.length === 0 ? (
            <p className="p-2 text-xs text-muted-foreground">
              {t("detail.worlds.advancementsEmpty")}
            </p>
          ) : (
            advancements.map((item) => (
              <div
                key={item.id}
                className="flex items-center gap-2 rounded-xl bg-card px-2.5 py-2"
              >
                {item.done ? (
                  <CircleCheck className="h-4 w-4 shrink-0 text-primary" />
                ) : (
                  <Circle className="h-4 w-4 shrink-0 text-muted-foreground" />
                )}
                <div className="min-w-0 flex-1">
                  <p className="truncate text-xs font-medium">{item.title}</p>
                  <p className="truncate text-[10px] text-muted-foreground">
                    {item.category}
                  </p>
                </div>
                {item.done ? (
                  <Badge variant="secondary" className="text-[10px]">
                    {t("detail.worlds.advancementsDone")}
                  </Badge>
                ) : null}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}

export function WorldsTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const dataDir = useAppStore((state) => state.system?.dataDir ?? "");
  const running = useGameStore(
    (state) => state.running && state.instanceId === instance.id,
  );
  const [busy, setBusy] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<WorldEntry | null>(null);
  const [restoreTarget, setRestoreTarget] = useState<WorldBackup | null>(null);
  const [backupDeleteTarget, setBackupDeleteTarget] = useState<WorldBackup | null>(null);
  const [detailsTarget, setDetailsTarget] = useState<WorldEntry | null>(null);
  const [editTarget, setEditTarget] = useState<WorldEntry | null>(null);
  const [editName, setEditName] = useState("");
  const [editMode, setEditMode] = useState<string>("survival");
  const [editDifficulty, setEditDifficulty] = useState<string>("normal");
  const [editCheats, setEditCheats] = useState(false);
  const [editHardcore, setEditHardcore] = useState(false);
  const [renameTarget, setRenameTarget] = useState<WorldEntry | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const [iconTarget, setIconTarget] = useState<WorldEntry | null>(null);

  const worlds = useQuery({
    queryKey: ["worlds", instance.id],
    queryFn: () => api.listWorlds(instance.id),
  });

  const backups = useQuery({
    queryKey: ["world-backups", instance.id],
    queryFn: () => api.listWorldBackups(instance.id),
  });

  const screenshots = useQuery({
    queryKey: ["screenshots", instance.id],
    queryFn: () => api.listScreenshots(instance.id),
    enabled: !!iconTarget,
  });

  async function backup(world: WorldEntry) {
    setBusy(`backup:${world.folder}`);
    try {
      await api.backupWorld(instance.id, world.folder);
      await backups.refetch();
      toast.success(t("detail.worlds.backedUp"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function remove() {
    if (!deleteTarget) return;
    setBusy(deleteTarget.folder);
    try {
      await api.deleteWorld(instance.id, deleteTarget.folder);
      await worlds.refetch();
      setDeleteTarget(null);
      toast.success(t("common.deleted"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function restore() {
    if (!restoreTarget) return;
    setBusy(restoreTarget.fileName);
    try {
      await api.restoreWorldBackup(instance.id, restoreTarget.fileName);
      await worlds.refetch();
      await queryClient.invalidateQueries({ queryKey: ["worlds", instance.id] });
      toast.success(t("detail.worlds.restored"));
      setRestoreTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function removeBackup() {
    if (!backupDeleteTarget) return;
    setBusy(backupDeleteTarget.fileName);
    try {
      await api.deleteWorldBackup(instance.id, backupDeleteTarget.fileName);
      await backups.refetch();
      toast.success(t("common.deleted"));
      setBackupDeleteTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function importWorld() {
    if (!isTauri()) return;
    try {
      const picked = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "World ZIP", extensions: ["zip"] }],
      });
      const source = Array.isArray(picked) ? picked[0] : picked;
      if (!source) return;
      setBusy("import");
      await api.importWorld(instance.id, source);
      await worlds.refetch();
      toast.success(t("detail.worlds.imported"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function exportWorld(world: WorldEntry) {
    if (!isTauri()) return;
    setBusy(`export:${world.folder}`);
    try {
      const destination = await save({
        defaultPath: `${world.name.replace(/[\\/:*?"<>|]/g, "_")}.zip`,
        filters: [{ name: "World ZIP", extensions: ["zip"] }],
      });
      if (!destination) return;
      await api.exportWorld(instance.id, world.folder, destination);
      toast.success(t("detail.worlds.exported"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function duplicateWorld(world: WorldEntry) {
    setBusy(`dup:${world.folder}`);
    try {
      await api.duplicateWorld(instance.id, world.folder);
      await worlds.refetch();
      toast.success(t("detail.worlds.duplicated"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function applyIcon(world: WorldEntry, source: string) {
    setBusy(`icon:${world.folder}`);
    try {
      const updated = await api.setWorldIcon(instance.id, world.folder, source);
      if (world.icon) clearImageCache(world.icon);
      if (updated.icon) clearImageCache(updated.icon);
      await worlds.refetch();
      setIconTarget(null);
      toast.success(t("detail.worlds.iconUpdated"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function pickIconFile(world: WorldEntry) {
    if (!isTauri()) return;
    try {
      const picked = await open({
        multiple: false,
        directory: false,
        filters: [
          { name: "Image", extensions: ["png", "jpg", "jpeg"] },
        ],
      });
      const source = Array.isArray(picked) ? picked[0] : picked;
      if (!source) return;
      await applyIcon(world, source);
    } catch (error) {
      toastError(t, error);
    }
  }

  function openEdit(world: WorldEntry) {
    setEditTarget(world);
    setEditName(world.name);
    setEditMode(world.gameMode ?? "survival");
    setEditDifficulty(world.difficulty ?? "normal");
    setEditCheats(world.cheats);
    setEditHardcore(world.hardcore);
  }

  async function submitEdit() {
    if (!editTarget) return;
    const name = editName.trim();
    if (!name) return;
    setBusy("edit");
    try {
      await api.updateWorld(instance.id, editTarget.folder, {
        name,
        gameMode: editMode,
        difficulty: editDifficulty,
        cheats: editCheats,
        hardcore: editHardcore,
      });
      await worlds.refetch();
      setEditTarget(null);
      toast.success(t("detail.worlds.saved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  function openRename(world: WorldEntry) {
    setRenameTarget(world);
    setRenameValue(world.folder);
  }

  async function submitRename() {
    if (!renameTarget) return;
    const value = renameValue.trim();
    if (!value || value === renameTarget.folder) {
      setRenameTarget(null);
      return;
    }
    setBusy("rename");
    try {
      await api.renameWorldFolder(instance.id, renameTarget.folder, value);
      await worlds.refetch();
      setRenameTarget(null);
      toast.success(t("detail.worlds.renamed"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  function openFolder(world: WorldEntry) {
    if (!dataDir) return;
    void api
      .openPath(`${dataDir}/instances/${instance.id}/minecraft/saves/${world.folder}`)
      .catch((error) => toastError(t, error));
  }

  const backupList = backups.data ?? [];
  const list = worlds.data ?? [];

  if (worlds.isPending) {
    return <p className="text-sm text-muted-foreground">{t("common.loading")}</p>;
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-xs text-muted-foreground">
          {list.length > 0 ? `${list.length}` : ""}
        </p>
        <Button
          variant="outline"
          size="sm"
          onClick={() => void importWorld()}
          loading={busy === "import"}
          disabled={running}
        >
          <Upload className="h-3.5 w-3.5" />
          {t("detail.worlds.import")}
        </Button>
      </div>

      {running ? (
        <p className="rounded-2xl bg-amber-500/[0.08] p-3 text-[11px] text-amber-700 dark:text-amber-400">
          {t("detail.worlds.runningHint")}
        </p>
      ) : null}

      {list.length === 0 ? (
        <EmptyState
          icon={Globe2}
          title={t("detail.worlds.empty")}
          description={t("detail.worlds.emptyDesc")}
          action={
            <Button
              variant="outline"
              onClick={() => void importWorld()}
              disabled={running}
            >
              <Upload className="h-4 w-4" />
              {t("detail.worlds.import")}
            </Button>
          }
        />
      ) : (
        <div className="space-y-2">
          {list.map((world) => (
            <div
              key={world.folder}
              className="flex flex-col gap-3 rounded-[20px] bg-card p-3"
            >
              <div className="flex min-w-0 items-center gap-3">
                <WorldIcon world={world} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <p className="truncate text-sm font-medium">{world.name}</p>
                    {world.hardcore ? (
                      <Badge variant="destructive" className="text-[10px]">
                        {t("detail.worlds.hardcore")}
                      </Badge>
                    ) : null}
                    <Badge variant="outline" className="text-[10px]">
                      {modeLabel(t, world.gameMode)}
                    </Badge>
                    <Badge variant="secondary" className="text-[10px]">
                      {difficultyLabel(t, world.difficulty)}
                    </Badge>
                  </div>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {world.folder} · {formatBytes(world.size)}
                    {world.version ? ` · ${world.version}` : ""}
                    {world.lastPlayed ? ` · ${formatDate(world.lastPlayed)}` : ""}
                  </p>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {world.seed ? `${t("detail.worlds.seed")}: ${world.seed} · ` : ""}
                    {world.cheats
                      ? t("detail.worlds.cheatsOn")
                      : t("detail.worlds.cheatsOff")}
                  </p>
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => setDetailsTarget(world)}
                >
                  <ChartColumn className="h-3.5 w-3.5" />
                  {t("detail.worlds.details")}
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={running}
                  onClick={() => openEdit(world)}
                >
                  <Pencil className="h-3.5 w-3.5" />
                  {t("detail.worlds.edit")}
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={running}
                  loading={busy === `backup:${world.folder}`}
                  onClick={() => void backup(world)}
                >
                  <HardDriveDownload className="h-3.5 w-3.5" />
                  {t("detail.worlds.backup")}
                </Button>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="ghost" size="icon-sm">
                      <MoreHorizontal className="h-4 w-4" />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-56">
                    <DropdownMenuItem onSelect={() => openFolder(world)}>
                      <FolderOpen />
                      {t("common.openFolder")}
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      disabled={running}
                      onSelect={() => void exportWorld(world)}
                    >
                      <Download />
                      {t("detail.worlds.export")}
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      disabled={running}
                      onSelect={() => void duplicateWorld(world)}
                    >
                      <Copy />
                      {t("detail.worlds.duplicate")}
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      disabled={running}
                      onSelect={() => openRename(world)}
                    >
                      <FolderPen />
                      {t("detail.worlds.renameFolder")}
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      disabled={running}
                      onSelect={() => setIconTarget(world)}
                    >
                      <ImagePlus />
                      {t("detail.worlds.setIcon")}
                    </DropdownMenuItem>
                    <DropdownMenuSeparator />
                    <DropdownMenuItem
                      destructive
                      disabled={running}
                      onSelect={() => setDeleteTarget(world)}
                    >
                      <Trash2 />
                      {t("detail.worlds.delete")}
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              </div>
            </div>
          ))}
        </div>
      )}

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Clock3 className="h-4 w-4 text-primary" />
            {t("detail.worlds.backups")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          {backups.isPending ? (
            <p className="text-sm text-muted-foreground">{t("common.loading")}</p>
          ) : backupList.length === 0 ? (
            <p className="text-[11px] text-muted-foreground">
              {t("detail.worlds.noBackups")}
            </p>
          ) : (
            backupList.map((entry) => (
              <div
                key={entry.fileName}
                className="flex flex-col gap-2 rounded-[18px] bg-card p-3 sm:flex-row sm:items-center"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <p className="truncate text-sm font-medium">{entry.fileName}</p>
                    {entry.automatic ? (
                      <Badge variant="secondary" className="text-[10px]">
                        {t("detail.worlds.automatic")}
                      </Badge>
                    ) : null}
                  </div>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {formatBytes(entry.size)} · {formatDate(entry.modified)}
                  </p>
                </div>
                <div className="flex items-center gap-1.5">
                  <Button
                    variant="outline"
                    size="sm"
                    loading={busy === entry.fileName}
                    onClick={() => setRestoreTarget(entry)}
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                    {t("detail.worlds.restore")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="text-muted-foreground hover:text-destructive"
                    onClick={() => setBackupDeleteTarget(entry)}
                  >
                    <Trash2 className="h-4 w-4" />
                  </Button>
                </div>
              </div>
            ))
          )}
        </CardContent>
      </Card>

      <Dialog
        open={!!detailsTarget}
        onOpenChange={(openState) => !openState && setDetailsTarget(null)}
      >
        <DialogContent className="max-h-[85vh] max-w-2xl overflow-y-auto">
          <DialogHeader>
            <DialogTitle>
              {t("detail.worlds.detailsTitle", {
                name: detailsTarget?.name ?? "",
              })}
            </DialogTitle>
            <DialogDescription>{t("detail.worlds.details")}</DialogDescription>
          </DialogHeader>
          {detailsTarget ? (
            <WorldDetailsPanel
              instanceId={instance.id}
              world={detailsTarget}
            />
          ) : null}
          <DialogFooter>
            <Button variant="outline" onClick={() => setDetailsTarget(null)}>
              {t("common.close")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!editTarget}
        onOpenChange={(openState) => !openState && setEditTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("detail.worlds.editTitle")}</DialogTitle>
            <DialogDescription>{t("detail.worlds.editDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor="world-edit-name">{t("detail.worlds.name")}</Label>
              <Input
                id="world-edit-name"
                value={editName}
                maxLength={80}
                onChange={(event) => setEditName(event.target.value)}
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label>{t("detail.worlds.gameMode")}</Label>
                <Select value={editMode} onValueChange={setEditMode}>
                  <SelectTrigger className="h-10 px-3 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {GAME_MODES.map((mode) => (
                      <SelectItem key={mode} value={mode}>
                        {modeLabel(t, mode)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div className="space-y-1.5">
                <Label>{t("detail.worlds.difficulty")}</Label>
                <Select value={editDifficulty} onValueChange={setEditDifficulty}>
                  <SelectTrigger className="h-10 px-3 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {DIFFICULTIES.map((difficulty) => (
                      <SelectItem key={difficulty} value={difficulty}>
                        {difficultyLabel(t, difficulty)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            </div>
            <div className="flex items-center justify-between gap-3 rounded-2xl bg-muted/40 p-3">
              <Label className="cursor-pointer">{t("detail.worlds.cheats")}</Label>
              <Switch checked={editCheats} onCheckedChange={setEditCheats} />
            </div>
            <div className="flex items-center justify-between gap-3 rounded-2xl bg-muted/40 p-3">
              <Label className="cursor-pointer">{t("detail.worlds.hardcore")}</Label>
              <Switch checked={editHardcore} onCheckedChange={setEditHardcore} />
            </div>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setEditTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              onClick={() => void submitEdit()}
              loading={busy === "edit"}
              disabled={running || !editName.trim()}
            >
              <Save className="h-4 w-4" />
              {t("common.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!renameTarget}
        onOpenChange={(openState) => !openState && setRenameTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("detail.worlds.renameTitle")}</DialogTitle>
            <DialogDescription>{t("detail.worlds.renameDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-1.5">
            <Label htmlFor="world-rename-folder">{t("detail.worlds.folderName")}</Label>
            <Input
              id="world-rename-folder"
              value={renameValue}
              maxLength={64}
              onChange={(event) => setRenameValue(event.target.value)}
            />
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setRenameTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              onClick={() => void submitRename()}
              loading={busy === "rename"}
              disabled={running || !renameValue.trim()}
            >
              <Save className="h-4 w-4" />
              {t("common.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!iconTarget}
        onOpenChange={(openState) => !openState && setIconTarget(null)}
      >
        <DialogContent className="max-h-[85vh] max-w-lg overflow-y-auto">
          <DialogHeader>
            <DialogTitle>{t("detail.worlds.iconTitle")}</DialogTitle>
            <DialogDescription>{t("detail.worlds.iconDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-3">
            <Button
              variant="outline"
              size="sm"
              disabled={running || busy !== null}
              loading={busy?.startsWith("icon:") ?? false}
              onClick={() => iconTarget && void pickIconFile(iconTarget)}
            >
              <ImagePlus className="h-3.5 w-3.5" />
              {t("detail.worlds.iconChooseFile")}
            </Button>
            {screenshots.isPending ? (
              <p className="text-xs text-muted-foreground">{t("common.loading")}</p>
            ) : (screenshots.data ?? []).length === 0 ? (
              <p className="rounded-2xl bg-muted/40 p-3 text-xs text-muted-foreground">
                {t("detail.worlds.iconEmpty")}
              </p>
            ) : (
              <div className="grid max-h-72 grid-cols-2 gap-2 overflow-y-auto sm:grid-cols-3">
                {(screenshots.data ?? []).map((file) => (
                  <ScreenshotOption
                    key={file.path}
                    path={file.path}
                    name={file.name}
                    disabled={running || busy !== null}
                    onSelect={() => {
                      if (iconTarget) void applyIcon(iconTarget, file.path);
                    }}
                  />
                ))}
              </div>
            )}
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setIconTarget(null)}>
              {t("common.close")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <ConfirmDialog
        open={!!deleteTarget}
        onOpenChange={(openState) => !openState && setDeleteTarget(null)}
        title={t("detail.worlds.deleteConfirm")}
        description={t("detail.worlds.deleteDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy === deleteTarget?.folder}
        onConfirm={() => void remove()}
      />
      <ConfirmDialog
        open={!!restoreTarget}
        onOpenChange={(openState) => !openState && setRestoreTarget(null)}
        title={t("detail.worlds.restoreConfirm")}
        description={t("detail.worlds.restoreDesc")}
        confirmLabel={t("detail.worlds.restore")}
        cancelLabel={t("common.cancel")}
        loading={busy === restoreTarget?.fileName}
        onConfirm={() => void restore()}
      />
      <ConfirmDialog
        open={!!backupDeleteTarget}
        onOpenChange={(openState) => !openState && setBackupDeleteTarget(null)}
        title={t("detail.worlds.deleteBackupConfirm")}
        description={t("detail.worlds.deleteBackupDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy === backupDeleteTarget?.fileName}
        onConfirm={() => void removeBackup()}
      />
    </div>
  );
}

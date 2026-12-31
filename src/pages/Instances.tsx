import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { useTranslation } from "react-i18next";
import { useNavigate, useSearchParams } from "react-router-dom";
import { save } from "@tauri-apps/plugin-dialog";
import {
  ArrowUpDown,
  Boxes,
  LayoutGrid,
  List,
  Plus,
  RefreshCw,
  Search,
  Upload,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { PageHeader } from "@/components/common/PageHeader";
import { EmptyState } from "@/components/common/EmptyState";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { PromptDialog } from "@/components/common/PromptDialog";
import { InstanceCard } from "@/components/InstanceCard";
import { CreateInstanceDialog } from "@/components/instance/CreateInstanceDialog";
import { ImportDialog } from "@/components/instance/ImportDialog";
import { api, isTauri } from "@/lib/api";
import { localizeLabeledMessage } from "@/lib/backendText";
import { toastError } from "@/lib/errors";
import { formatBytes } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import { useGameStore } from "@/stores/game";
import type { Instance, ModAnalysis } from "@/types";

type SortMode = "recent" | "name" | "playtime" | "manual";
type ViewMode = "grid" | "compact";

const VIEW_KEY = "lunex.instances.view";
const ORDER_KEY = "lunex.instances.order";
const UNDO_MS = 8000;

function readView(): ViewMode {
  try {
    return localStorage.getItem(VIEW_KEY) === "compact" ? "compact" : "grid";
  } catch {
    return "grid";
  }
}

function readOrder(): string[] {
  try {
    const raw = localStorage.getItem(ORDER_KEY);
    const parsed = raw ? (JSON.parse(raw) as unknown) : null;
    return Array.isArray(parsed)
      ? parsed.filter((value): value is string => typeof value === "string")
      : [];
  } catch {
    return [];
  }
}

function persistOrder(order: string[]) {
  try {
    localStorage.setItem(ORDER_KEY, JSON.stringify(order));
  } catch {
  }
}

export default function Instances() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const instances = useAppStore((state) => state.instances);
  const groups = useAppStore((state) => state.groups);
  const patchInstance = useAppStore((state) => state.patchInstance);
  const removeInstance = useAppStore((state) => state.removeInstance);
  const refreshInstances = useAppStore((state) => state.refreshInstances);
  const running = useGameStore((state) => state.running);
  const runningId = useGameStore((state) => state.instanceId);

  const [query, setQuery] = useState("");
  const [group, setGroup] = useState("__all__");
  const [sort, setSort] = useState<SortMode>("recent");
  const [view, setView] = useState<ViewMode>(readView);
  const [order, setOrder] = useState<string[]>(readOrder);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [dropTargetId, setDropTargetId] = useState<string | null>(null);
  const [hiddenIds, setHiddenIds] = useState<Set<string>>(() => new Set());
  const deleteTimers = useRef<Map<string, number>>(new Map());
  const [createOpen, setCreateOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [renameTarget, setRenameTarget] = useState<Instance | null>(null);
  const [copyTarget, setCopyTarget] = useState<Instance | null>(null);
  const [busy, setBusy] = useState(false);
  const [launchingId, setLaunchingId] = useState<string | null>(null);
  const [usage, setUsage] = useState<Record<string, number>>({});
  const [updatingAll, setUpdatingAll] = useState(false);
  const [preflight, setPreflight] = useState<{
    instance: Instance;
    analysis: ModAnalysis;
  } | null>(null);
  const [searchParams, setSearchParams] = useSearchParams();

  useEffect(() => {
    if (searchParams.get("create") !== "1") return;
    setCreateOpen(true);
    const next = new URLSearchParams(searchParams);
    next.delete("create");
    setSearchParams(next, { replace: true });
  }, [searchParams, setSearchParams]);

  useEffect(() => {
    if (!isTauri()) return;
    let alive = true;
    void api
      .instancesDiskUsage()
      .then((items) => {
        if (!alive) return;
        setUsage(
          Object.fromEntries(items.map((item) => [item.instanceId, item.bytes])),
        );
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [instances.length]);

  useEffect(() => {
    try {
      localStorage.setItem(VIEW_KEY, view);
    } catch {
    }
  }, [view]);

  useEffect(() => {
    setOrder((prev) => {
      const known = new Set(instances.map((item) => item.id));
      const next = prev.filter((id) => known.has(id));
      for (const instance of instances) {
        if (!next.includes(instance.id)) next.push(instance.id);
      }
      const same =
        next.length === prev.length && next.every((id, index) => id === prev[index]);
      if (same) return prev;
      persistOrder(next);
      return next;
    });
  }, [instances]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const orderIndex = new Map(order.map((id, index) => [id, index]));
    const result = instances.filter((instance) => {
      if (hiddenIds.has(instance.id)) return false;
      const instanceGroup = instance.group ?? "";
      if (group === "__none__") {
        if (instanceGroup) return false;
      } else if (group !== "__all__" && instanceGroup !== group) {
        return false;
      }
      if (!needle) return true;
      return (
        instance.name.toLowerCase().includes(needle) ||
        instance.gameVersion.toLowerCase().includes(needle)
      );
    });
    result.sort((a, b) => {
      if (sort === "name") return a.name.localeCompare(b.name, "ru");
      if (sort === "playtime") return b.playTimeSecs - a.playTimeSecs;
      if (sort === "manual") {
        return (
          (orderIndex.get(a.id) ?? Number.MAX_SAFE_INTEGER) -
          (orderIndex.get(b.id) ?? Number.MAX_SAFE_INTEGER)
        );
      }
      return (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0);
    });
    return result;
  }, [instances, query, group, sort, order, hiddenIds]);

  const visibleCount = instances.filter((item) => !hiddenIds.has(item.id)).length;
  const totalBytes = useMemo(
    () => Object.values(usage).reduce((sum, bytes) => sum + bytes, 0),
    [usage],
  );

  async function play(instance: Instance, force = false) {
    setLaunchingId(instance.id);
    try {
      if (!force) {
        const analysis = await api.analyzeMods(instance.id).catch(() => null);
        if (
          analysis &&
          (analysis.conflicts.length > 0 || analysis.missing.length > 0)
        ) {
          setPreflight({ instance, analysis });
          return;
        }
      }
      await api.launchInstance(instance.id);
    } catch (error) {
      toastError(t, error);
    } finally {
      setLaunchingId(null);
    }
  }

  function launchAnyway() {
    if (!preflight) return;
    const target = preflight.instance;
    setPreflight(null);
    void play(target, true);
  }

  async function stop() {
    try {
      await api.stopGame();
    } catch (error) {
      toastError(t, error);
    }
  }

  async function updateEverything() {
    setUpdatingAll(true);
    try {
      const report = await api.updateAllModsEverywhere();
      if (report.updated === 0 && report.errors.length > 0) {
        toast.error(localizeLabeledMessage(t, report.errors[0]));
      } else {
        toast.success(
          t("instances.updateAllDone", {
            count: report.updated,
            instances: report.instances,
          }),
        );
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setUpdatingAll(false);
    }
  }

  async function rename(name: string) {
    if (!renameTarget) return;
    setBusy(true);
    try {
      const updated = await api.renameInstance(renameTarget.id, name);
      patchInstance(updated);
      toast.success(t("instances.renamed"));
      setRenameTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function copy(name: string) {
    if (!copyTarget) return;
    setBusy(true);
    try {
      const created = await api.copyInstance(copyTarget.id, name);
      patchInstance(created);
      await refreshInstances();
      toast.success(t("instances.copied"));
      setCopyTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  function requestDelete(instance: Instance) {
    const id = instance.id;
    setHiddenIds((prev) => new Set(prev).add(id));
    let undone = false;
    const timer = window.setTimeout(() => {
      deleteTimers.current.delete(id);
      if (undone) return;
      void finalizeDelete(instance);
    }, UNDO_MS);
    deleteTimers.current.set(id, timer);

    toast(t("common.deleted"), {
      description: instance.name,
      duration: UNDO_MS,
      action: {
        label: t("common.undo"),
        onClick: () => {
          undone = true;
          const pending = deleteTimers.current.get(id);
          if (pending) window.clearTimeout(pending);
          deleteTimers.current.delete(id);
          setHiddenIds((prev) => {
            const next = new Set(prev);
            next.delete(id);
            return next;
          });
          toast.success(t("common.restored"));
        },
      },
    });
  }

  async function finalizeDelete(instance: Instance) {
    try {
      await api.deleteInstance(instance.id);
      removeInstance(instance.id);
    } catch (error) {
      setHiddenIds((prev) => {
        const next = new Set(prev);
        next.delete(instance.id);
        return next;
      });
      toastError(t, error);
    }
  }

  async function exportPack(instance: Instance) {
    if (!isTauri()) return;
    try {
      const destination = await save({
        defaultPath: `${instance.name.replace(/[\\/:*?"<>|]/g, "_")}.mrpack`,
        filters: [{ name: "Modrinth modpack", extensions: ["mrpack"] }],
      });
      if (!destination) return;
      await api.exportModpack(instance.id, "mrpack", destination);
      toast.success(t("detail.settings.exported"));
    } catch (error) {
      toastError(t, error);
    }
  }

  function dropOn(sourceId: string, targetId: string) {
    if (!sourceId || sourceId === targetId) return;
    setOrder((prev) => {
      const base = [...prev];
      for (const instance of instances) {
        if (!base.includes(instance.id)) base.push(instance.id);
      }
      const from = base.indexOf(sourceId);
      const to = base.indexOf(targetId);
      if (from < 0 || to < 0) return prev;
      const [moved] = base.splice(from, 1);
      base.splice(to, 0, moved);
      persistOrder(base);
      return base;
    });
    setSort("manual");
  }

  function startPointerDrag(
    event: ReactPointerEvent<HTMLDivElement>,
    sourceId: string,
  ) {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement;
    if (target.closest("button, a, input, select, textarea, [role='menu']")) {
      return;
    }
    const startX = event.clientX;
    const startY = event.clientY;
    let active = false;
    let targetId: string | null = null;

    const move = (pointer: PointerEvent) => {
      if (!active) {
        if (Math.hypot(pointer.clientX - startX, pointer.clientY - startY) < 7) {
          return;
        }
        active = true;
        setSort("manual");
        setDraggingId(sourceId);
      }
      const element = document
        .elementFromPoint(pointer.clientX, pointer.clientY)
        ?.closest<HTMLElement>("[data-instance-id]");
      targetId = element?.dataset.instanceId ?? null;
      setDropTargetId(targetId);
    };

    const finish = () => {
      window.removeEventListener("pointermove", move);
      if (active && targetId) dropOn(sourceId, targetId);
      setDraggingId(null);
      setDropTargetId(null);
    };

    window.addEventListener("pointermove", move, { passive: true });
    window.addEventListener("pointerup", finish, { once: true });
  }

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-5 px-6 pb-10 pt-5">
      <PageHeader
        title={t("instances.title")}
        description={t("instances.subtitle")}
        actions={
          <>
            <Button
              variant="outline"
              size="icon"
              onClick={() => void refreshInstances()}
              title={t("common.refresh")}
            >
              <RefreshCw className="h-4 w-4" />
            </Button>
            <Button
              variant="outline"
              loading={updatingAll}
              onClick={() => void updateEverything()}
              disabled={instances.length === 0}
              title={t("instances.updateAllHint")}
            >
              <RefreshCw className="h-4 w-4" />
              {t("instances.updateAll")}
            </Button>
            <Button variant="outline" onClick={() => setImportOpen(true)}>
              <Upload className="h-4 w-4" />
              {t("instances.import")}
            </Button>
            <Button onClick={() => setCreateOpen(true)}>
              <Plus className="h-4 w-4" />
              {t("instances.create")}
            </Button>
          </>
        }
      />

      <div className="flex flex-col gap-2 sm:flex-row">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("instances.search")}
            className="pl-11"
          />
        </div>
        <Select value={group} onValueChange={setGroup}>
          <SelectTrigger className="sm:w-48">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="__all__">{t("instances.allGroups")}</SelectItem>
            {groups.map((item) => (
              <SelectItem key={item} value={item}>
                {item}
              </SelectItem>
            ))}
            <SelectItem value="__none__">{t("instances.noGroup")}</SelectItem>
          </SelectContent>
        </Select>
        <Select value={sort} onValueChange={(value) => setSort(value as SortMode)}>
          <SelectTrigger className="sm:w-60">
            <ArrowUpDown className="mr-1 h-4 w-4 shrink-0 opacity-60" />
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="recent">{t("instances.sort.recent")}</SelectItem>
            <SelectItem value="name">{t("instances.sort.name")}</SelectItem>
            <SelectItem value="playtime">{t("instances.sort.playtime")}</SelectItem>
            <SelectItem value="manual">{t("instances.sort.manual")}</SelectItem>
          </SelectContent>
        </Select>
        <Segmented
          value={view}
          onChange={setView}
          size="sm"
          fill={false}
          className="shrink-0"
          options={[
            {
              value: "grid",
              icon: LayoutGrid,
              label: "",
              ariaLabel: t("instances.view.grid"),
            },
            {
              value: "compact",
              icon: List,
              label: "",
              ariaLabel: t("instances.view.compact"),
            },
          ]}
        />
      </div>

      {instances.length > 0 ? (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 px-1 text-xs font-semibold text-muted-foreground">
          <span>
            {t("instances.shown", { shown: filtered.length, total: visibleCount })}
          </span>
          {filtered.length > 1 ? (
            <span className="text-[11px] font-medium opacity-70">
              {t("instances.dragHint")}
            </span>
          ) : null}
          {totalBytes > 0 ? (
            <span className="text-[11px] font-medium opacity-70">
              {t("instances.diskTotal", { size: formatBytes(totalBytes) })}
            </span>
          ) : null}
        </div>
      ) : null}

      {instances.length === 0 ? (
        <EmptyState
          icon={Boxes}
          title={t("instances.noInstances")}
          description={t("instances.noInstancesDesc")}
          action={
            <Button onClick={() => setCreateOpen(true)}>
              <Plus className="h-4 w-4" />
              {t("instances.create")}
            </Button>
          }
        />
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={Search}
          title={t("instances.noMatches")}
          description={t("instances.noMatchesDesc")}
        />
      ) : (
        <div
          className={
            view === "compact"
              ? "space-y-2"
              : "md3-stagger grid gap-3 sm:grid-cols-2 xl:grid-cols-3"
          }
        >
          {filtered.map((instance) => (
            <div
              key={instance.id}
              data-instance-id={instance.id}
              onPointerDown={(event) => startPointerDrag(event, instance.id)}
              className={cn(
                "min-w-0 select-none rounded-[28px] transition-shadow",
                draggingId === instance.id && "opacity-40",
                dropTargetId === instance.id &&
                  draggingId !== instance.id &&
                  "ring-2 ring-primary/70",
              )}
            >
              <InstanceCard
                instance={instance}
                compact={view === "compact"}
                showDragHandle={filtered.length > 1}
                sizeBytes={usage[instance.id]}
                running={running && runningId === instance.id}
                onPlay={(item) => void play(item)}
                onStop={() => void stop()}
                onCopy={setCopyTarget}
                onRename={setRenameTarget}
                onDelete={requestDelete}
                onOpenFolder={(item) =>
                  void api
                    .openInstanceFolder(item.id)
                    .catch((error) => toastError(t, error))
                }
                onExport={(item) => void exportPack(item)}
                onOpen={() => navigate(`/instances/${instance.id}`)}
                className={launchingId === instance.id ? "opacity-80" : undefined}
              />
            </div>
          ))}
        </div>
      )}

      <CreateInstanceDialog open={createOpen} onOpenChange={setCreateOpen} />
      <ImportDialog open={importOpen} onOpenChange={setImportOpen} />

      <PromptDialog
        open={!!renameTarget}
        onOpenChange={(open) => !open && setRenameTarget(null)}
        title={t("instances.renameTitle")}
        label={t("instances.newName")}
        defaultValue={renameTarget?.name ?? ""}
        confirmLabel={t("common.save")}
        cancelLabel={t("common.cancel")}
        loading={busy}
        onSubmit={(value) => void rename(value)}
      />
      <PromptDialog
        open={!!copyTarget}
        onOpenChange={(open) => !open && setCopyTarget(null)}
        title={t("instances.copyTitle")}
        label={t("instances.newName")}
        defaultValue={copyTarget ? `${copyTarget.name} (copy)` : ""}
        confirmLabel={t("common.create")}
        cancelLabel={t("common.cancel")}
        loading={busy}
        onSubmit={(value) => void copy(value)}
      />

      <ConfirmDialog
        open={!!preflight}
        onOpenChange={(openState) => !openState && setPreflight(null)}
        title={t("instances.preflightTitle")}
        description={
          preflight ? (
            <div className="space-y-2 text-xs">
              <p>{t("instances.preflightDesc")}</p>
              {preflight.analysis.conflicts.length > 0 ? (
                <div>
                  <p className="font-semibold text-foreground">
                    {t("detail.mods.conflicts", {
                      count: preflight.analysis.conflicts.length,
                    })}
                  </p>
                  <ul className="mt-1 space-y-0.5">
                    {preflight.analysis.conflicts.slice(0, 5).map((issue) => (
                      <li key={`${issue.fileName}-${issue.reason}`} className="truncate">
                        {issue.title} — {issue.detail}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              {preflight.analysis.missing.length > 0 ? (
                <div>
                  <p className="font-semibold text-foreground">
                    {t("instances.preflightMissing", {
                      count: preflight.analysis.missing.length,
                    })}
                  </p>
                  <ul className="mt-1 space-y-0.5">
                    {preflight.analysis.missing.slice(0, 5).map((issue) => (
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
        loading={!!launchingId}
        onConfirm={launchAnyway}
      />
    </div>
  );
}

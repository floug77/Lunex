import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ArrowRightLeft,
  Clock3,
  Copy,
  Download,
  ExternalLink,
  EyeOff,
  FileArchive,
  History,
  PackagePlus,
  Pin,
  Plus,
  RefreshCw,
  RotateCcw,
  Scissors,
  Search,
  Settings2,
  Trash2,
  Upload,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { EmptyState } from "@/components/common/EmptyState";
import { Reveal } from "@/components/common/Reveal";
import { api, isTauri } from "@/lib/api";
import {
  localizeMigrationDetail,
  localizeWarning,
} from "@/lib/backendText";
import { toastError } from "@/lib/errors";
import { formatBytes, formatDate, formatDateTime, loaderLabel } from "@/lib/format";
import { useImageSrc } from "@/lib/useImage";
import { useAppStore } from "@/stores/app";
import { useGameStore } from "@/stores/game";
import type {
  Instance,
  ModBackup,
  ModEntry,
  ModMigrationIssue,
  ModMigrationResult,
  ModUpdate,
  ModUpdatePref,
  ModVersionEntry,
} from "@/types";

function compareVersions(a: string, b: string): number {
  const left = a.split(/[.-]/).map((part) => Number.parseInt(part, 10) || 0);
  const right = b.split(/[.-]/).map((part) => Number.parseInt(part, 10) || 0);
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const x = left[index] ?? 0;
    const y = right[index] ?? 0;
    if (x !== y) return x < y ? -1 : 1;
  }
  return 0;
}

function requirementMatches(requirement: string, version: string): boolean {
  const raw = requirement.trim();
  if (!raw || raw === "*") return true;

  const range = raw.match(/^[\[(]\s*([^,\s]+)\s*,\s*([^\])]+?)\s*[\])]$/);
  if (range) {
    const low = compareVersions(version, range[1]);
    const high = compareVersions(version, range[2]);
    const lowOk = raw.startsWith("[") ? low >= 0 : low > 0;
    const highOk = raw.endsWith("]") ? high <= 0 : high < 0;
    return lowOk && highOk;
  }

  const groups = raw
    .split("||")
    .map((part) => part.trim())
    .filter(Boolean);

  return groups.some((group) => {
    if (group === "*") return true;

    const constraints = group.match(/(>=|<=|>|<|=)\s*(\d+(?:\.\d+){0,3})/g);
    if (constraints && constraints.length > 0) {
      return constraints.every((constraint) => {
        const parsed = constraint.match(/(>=|<=|>|<|=)\s*(.+)/);
        if (!parsed) return true;
        const comparison = compareVersions(version, parsed[2]);
        switch (parsed[1]) {
          case ">=":
            return comparison >= 0;
          case "<=":
            return comparison <= 0;
          case ">":
            return comparison > 0;
          case "<":
            return comparison < 0;
          default:
            return comparison === 0;
        }
      });
    }

    const wildcard = group.match(/^(\d+(?:\.\d+){0,2})\.(?:\*|x)$/i);
    if (wildcard) {
      return version === wildcard[1] || version.startsWith(`${wildcard[1]}.`);
    }

    const tokens = group.match(/\d+(?:\.\d+){0,3}/g) ?? [];
    if (tokens.length === 0) return true;
    return tokens.some((token) => token === version);
  });
}

function ModIcon({ mod }: { mod: ModEntry }) {
  const src = useImageSrc(mod.icon);
  return (
    <div className="flex h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-muted">
      {src ? (
        <img src={src} alt="" className="h-full w-full object-cover" />
      ) : (
        <FileArchive className="h-4 w-4 text-muted-foreground" />
      )}
    </div>
  );
}

export function ModsTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [hiddenMods, setHiddenMods] = useState<Set<string>>(() => new Set());
  const deleteTimers = useRef<Map<string, number>>(new Map());
  const [updates, setUpdates] = useState<ModUpdate[] | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [migrateOpen, setMigrateOpen] = useState(false);
  const [migrateTarget, setMigrateTarget] = useState("");
  const [migrateSelection, setMigrateSelection] = useState<Set<string>>(() => new Set());
  const [migrateOverwrite, setMigrateOverwrite] = useState(false);
  const [migrateMove, setMigrateMove] = useState(false);
  const [migrateDependencies, setMigrateDependencies] = useState(true);
  const [migrateBusy, setMigrateBusy] = useState(false);
  const [migrateResult, setMigrateResult] = useState<ModMigrationResult | null>(null);
  const [backupsOpen, setBackupsOpen] = useState(false);
  const [backupBusy, setBackupBusy] = useState<string | null>(null);
  const [restoreBackupTarget, setRestoreBackupTarget] = useState<ModBackup | null>(null);
  const [deleteBackupTarget, setDeleteBackupTarget] = useState<ModBackup | null>(null);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [settingsMod, setSettingsMod] = useState<ModEntry | null>(null);
  const [settingsChannel, setSettingsChannel] = useState<"release" | "beta" | "alpha">("release");
  const [settingsPinned, setSettingsPinned] = useState(false);
  const instances = useAppStore((state) => state.instances);
  const running = useGameStore(
    (state) => state.running && state.instanceId === instance.id,
  );

  const mods = useQuery({
    queryKey: ["mods", instance.id],
    queryFn: () => api.listMods(instance.id),
  });

  const backups = useQuery({
    queryKey: ["mod-backups", instance.id],
    queryFn: () => api.listModBackups(instance.id),
    enabled: backupsOpen,
  });

  const updateState = useQuery({
    queryKey: ["mod-update-state", instance.id],
    queryFn: () => api.getModUpdateState(instance.id),
  });
  const prefs = updateState.data?.prefs ?? [];
  const history = updateState.data?.history ?? [];
  const lastChecked =
    history.find((item) => item.kind === "check")?.checkedAt ??
    history[0]?.checkedAt ??
    null;

  function findPref(mod: ModEntry): ModUpdatePref | undefined {
    return prefs.find(
      (item) =>
        (!!mod.projectId && item.projectId === mod.projectId) ||
        (!!mod.modId && item.projectId === mod.modId) ||
        item.fileName === mod.fileName ||
        item.key === mod.fileName,
    );
  }

  function modProjectId(mod: ModEntry): string {
    return findPref(mod)?.projectId || mod.projectId || mod.modId || "";
  }

  const settingsProject = settingsMod ? modProjectId(settingsMod) : "";
  const versions = useQuery({
    queryKey: ["mod-versions", instance.id, settingsMod?.fileName ?? "", settingsProject],
    queryFn: () =>
      api.listModVersions(
        instance.id,
        settingsProject || null,
        settingsMod?.fileName ?? "",
      ),
    enabled: !!settingsMod,
  });
  const settingsPref = settingsMod ? findPref(settingsMod) : undefined;

  const loaderKey = (kind?: string) => (kind ?? "").trim().toLowerCase() || "vanilla";
  const compatibleTargets = useMemo(
    () =>
      instances.filter(
        (candidate) =>
          candidate.id !== instance.id &&
          loaderKey(candidate.loader.type) === loaderKey(instance.loader.type),
      ),
    [instances, instance.id, instance.loader.type],
  );
  const selectedTarget = compatibleTargets.find((candidate) => candidate.id === migrateTarget) ?? null;
  const modCount = mods.data?.length ?? 0;
  const allMigrateSelected = modCount > 0 && migrateSelection.size === modCount;
  const backupList = backups.data ?? [];

  function openMigrate() {
    const list = mods.data ?? [];
    setMigrateTarget(compatibleTargets[0]?.id ?? "");
    setMigrateSelection(new Set(list.map((mod) => mod.fileName)));
    setMigrateOverwrite(false);
    setMigrateMove(false);
    setMigrateDependencies(true);
    setMigrateResult(null);
    setMigrateOpen(true);
  }

  function toggleMigrateSelection(fileName: string, checked: boolean) {
    setMigrateSelection((prev) => {
      const next = new Set(prev);
      if (checked) next.add(fileName);
      else next.delete(fileName);
      return next;
    });
  }

  function setAllMigrateSelection(checked: boolean) {
    const list = mods.data ?? [];
    setMigrateSelection(
      checked ? new Set(list.map((mod) => mod.fileName)) : new Set(),
    );
  }

  function migrationIssueLabel(issue: ModMigrationIssue): string {
    if (issue.reason === "not_in_catalog") {
      return t("detail.mods.migrateReasonNotInCatalog");
    }
    if (issue.reason === "manual_download") {
      return t("detail.mods.migrateReasonManualDownload");
    }
    if (issue.reason === "curseforge_key_missing") {
      return t("detail.mods.migrateReasonCurseForgeKeyMissing");
    }
    if (issue.reason === "lookup_failed") {
      return t("detail.mods.migrateReasonLookupFailed", {
        detail: localizeMigrationDetail(t, issue.reason, issue.detail),
      });
    }
    if (issue.reason === "no_compatible_version") {
      return t("detail.mods.migrateReasonNoCompatibleVersion", {
        version: selectedTarget?.gameVersion ?? "—",
        loader: selectedTarget ? loaderLabel(selectedTarget.loader.type) : "—",
      });
    }
    if (issue.reason === "dependency_unknown") {
      return t("detail.mods.migrateReasonDependencyUnknown", {
        detail: issue.detail ?? issue.title,
      });
    }
    if (issue.reason === "dependency_conflict") {
      return t("detail.mods.migrateReasonDependencyConflict", {
        detail: issue.detail ?? issue.title,
      });
    }
    if (issue.reason === "dependency_invalid_name") {
      return t("detail.mods.migrateReasonDependencyInvalidName");
    }
    if (issue.reason === "install_failed") {
      return t("detail.mods.migrateReasonInstallFailed", {
        detail: localizeMigrationDetail(t, issue.reason, issue.detail),
      });
    }
    return t("detail.mods.migrateReasonUnknown");
  }

  function backupReasonLabel(reason: string): string {
    switch (reason) {
      case "manual":
        return t("detail.mods.backupReasonManual");
      case "before_delete":
        return t("detail.mods.backupReasonBeforeDelete");
      case "before_update":
        return t("detail.mods.backupReasonBeforeUpdate");
      case "before_install":
        return t("detail.mods.backupReasonBeforeInstall");
      case "before_migrate":
        return t("detail.mods.backupReasonBeforeMigrate");
      case "before_migrate_move":
        return t("detail.mods.backupReasonBeforeMigrateMove");
      case "before_restore":
        return t("detail.mods.backupReasonBeforeRestore");
      default:
        return t("detail.mods.backupReasonOther");
    }
  }

  async function createBackup() {
    setBackupBusy("create");
    try {
      await api.createModBackup(instance.id);
      await queryClient.invalidateQueries({
        queryKey: ["mod-backups", instance.id],
      });
      await backups.refetch();
      toast.success(t("detail.mods.backupCreated"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBackupBusy(null);
    }
  }

  async function restoreBackup() {
    if (!restoreBackupTarget) return;
    setBackupBusy(restoreBackupTarget.fileName);
    try {
      const restored = await api.restoreModBackup(
        instance.id,
        restoreBackupTarget.fileName,
      );
      await mods.refetch();
      await queryClient.invalidateQueries({
        queryKey: ["mod-backups", instance.id],
      });
      await backups.refetch();
      toast.success(t("detail.mods.backupRestored", { count: restored }));
      setRestoreBackupTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBackupBusy(null);
    }
  }

  async function removeBackup() {
    if (!deleteBackupTarget) return;
    setBackupBusy(deleteBackupTarget.fileName);
    try {
      await api.deleteModBackup(instance.id, deleteBackupTarget.fileName);
      await queryClient.invalidateQueries({
        queryKey: ["mod-backups", instance.id],
      });
      await backups.refetch();
      toast.success(t("common.deleted"));
      setDeleteBackupTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBackupBusy(null);
    }
  }

  async function applyPref(next: ModUpdatePref) {
    const state = await api.setModUpdatePref(instance.id, next);
    queryClient.setQueryData(["mod-update-state", instance.id], state);
    return state;
  }

  function buildPref(
    existing: ModUpdatePref | undefined,
    fallback: { projectId?: string | null; fileName: string; title?: string },
  ): ModUpdatePref {
    return {
      projectId: existing?.projectId || fallback.projectId || "",
      fileName: existing?.fileName || fallback.fileName,
      title: existing?.title || fallback.title || "",
      channel: existing?.channel || "release",
      pinnedVersion: existing?.pinnedVersion ?? null,
      ignoredVersionId: existing?.ignoredVersionId ?? null,
      ignoredVersion: existing?.ignoredVersion ?? null,
    };
  }

  function updatePrefFor(update: ModUpdate) {
    return prefs.find(
      (item) =>
        (!!update.projectId && item.projectId === update.projectId) ||
        item.fileName === update.fileName ||
        item.key === update.projectId ||
        item.key === update.fileName,
    );
  }

  async function ignoreUpdate(update: ModUpdate) {
    const existing = updatePrefFor(update);
    const next: ModUpdatePref = {
      ...buildPref(existing, {
        projectId: update.projectId,
        fileName: update.fileName,
        title: update.title,
      }),
      ignoredVersionId: update.versionId,
      ignoredVersion: update.newVersion,
    };
    try {
      await applyPref(next);
      setUpdates((current) =>
        current ? current.filter((item) => item.fileName !== update.fileName) : current,
      );
      toast.success(t("detail.mods.ignored"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function pinUpdate(update: ModUpdate) {
    const existing = updatePrefFor(update);
    const next: ModUpdatePref = {
      ...buildPref(existing, {
        projectId: update.projectId,
        fileName: update.fileName,
        title: update.title,
      }),
      pinnedVersion: update.currentVersion || existing?.pinnedVersion || "pinned",
    };
    try {
      await applyPref(next);
      setUpdates((current) =>
        current ? current.filter((item) => item.fileName !== update.fileName) : current,
      );
      toast.success(t("detail.mods.pinned"));
    } catch (error) {
      toastError(t, error);
    }
  }

  function openModSettings(mod: ModEntry) {
    const pref = findPref(mod);
    setSettingsMod(mod);
    const channel = pref?.channel;
    setSettingsChannel(
      channel === "beta" || channel === "alpha" ? channel : "release",
    );
    setSettingsPinned(!!pref?.pinnedVersion);
  }

  async function saveModSettings() {
    if (!settingsMod) return;
    const existing = findPref(settingsMod);
    const base = buildPref(existing, {
      projectId: settingsMod.projectId || settingsMod.modId,
      fileName: settingsMod.fileName,
      title: settingsMod.title,
    });
    const pinnedVersion = settingsPinned
      ? settingsMod.version || existing?.pinnedVersion || "pinned"
      : null;
    try {
      await applyPref({ ...base, channel: settingsChannel, pinnedVersion });
      toast.success(t("detail.mods.saved"));
      setSettingsMod(null);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function clearIgnoredVersion() {
    if (!settingsMod) return;
    const existing = findPref(settingsMod);
    const base = buildPref(existing, {
      projectId: settingsMod.projectId || settingsMod.modId,
      fileName: settingsMod.fileName,
      title: settingsMod.title,
    });
    const pinnedVersion = settingsPinned
      ? settingsMod.version || existing?.pinnedVersion || "pinned"
      : null;
    try {
      await applyPref({
        ...base,
        channel: settingsChannel,
        pinnedVersion,
        ignoredVersionId: null,
        ignoredVersion: null,
      });
      toast.success(t("detail.mods.saved"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function rollbackVersion(entry: ModVersionEntry) {
    if (!settingsMod) return;
    setBackupBusy(entry.backupFileName);
    try {
      const restored = await api.rollbackModVersion(
        instance.id,
        entry.backupFileName,
        settingsProject || null,
        settingsMod.fileName,
      );
      await mods.refetch();
      await versions.refetch();
      await queryClient.invalidateQueries({ queryKey: ["mod-backups", instance.id] });
      toast.success(t("detail.mods.rollbackDone", { fileName: restored }));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBackupBusy(null);
    }
  }

  async function submitMigrate() {
    if (!migrateTarget) return;
    const files = [...migrateSelection];
    if (files.length === 0) {
      toast.error(t("detail.mods.migrateNoMods"));
      return;
    }
    setMigrateBusy(true);
    try {
      const result = await api.migrateMods(
        instance.id,
        migrateTarget,
        files,
        migrateOverwrite,
        migrateMove,
        migrateDependencies,
      );
      setMigrateResult(result);
      await queryClient.invalidateQueries({ queryKey: ["mods", migrateTarget] });
      await queryClient.invalidateQueries({
        queryKey: ["mod-backups", migrateTarget],
      });
      if (result.moved.length > 0) {
        await queryClient.invalidateQueries({ queryKey: ["mods", instance.id] });
        await queryClient.invalidateQueries({
          queryKey: ["mod-backups", instance.id],
        });
      }
      const done =
        result.copied.length + result.overwritten.length + result.replaced.length;
      if (done > 0 || result.moved.length > 0) {
        toast.success(
          t("detail.mods.migrateDone", {
            copied: result.copied.length,
            replaced: result.replaced.length,
            overwritten: result.overwritten.length,
            unchanged: result.unchanged.length,
          }),
        );
      }
      if (
        result.conflicts.length === 0 &&
        result.missing.length === 0 &&
        result.failed.length === 0 &&
        result.unavailable.length === 0 &&
        result.unresolvedDependencies.length === 0
      ) {
        setMigrateOpen(false);
      } else if (result.conflicts.length > 0) {
        toast.message(t("detail.mods.migrateConflicts", { count: result.conflicts.length }));
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setMigrateBusy(false);
    }
  }

  const filtered = useMemo(() => {
    const needle = search.trim().toLowerCase();
    const list = (mods.data ?? []).filter((mod) => !hiddenMods.has(mod.fileName));
    if (!needle) return list;
    return list.filter(
      (mod) =>
        mod.title.toLowerCase().includes(needle) ||
        mod.fileName.toLowerCase().includes(needle) ||
        (mod.modId ?? "").toLowerCase().includes(needle),
    );
  }, [mods.data, search, hiddenMods]);

  const duplicateMods = useMemo(() => {
    const groups = new Map<string, ModEntry[]>();
    for (const mod of mods.data ?? []) {
      const key = (mod.modId || mod.title).trim().toLowerCase();
      if (!key) continue;
      const list = groups.get(key) ?? [];
      list.push(mod);
      groups.set(key, list);
    }
    return [...groups.values()].filter((list) => list.length > 1);
  }, [mods.data]);

  const conflicts = useMemo(() => {
    const loader = instance.loader.type;
    const result: {
      mod: ModEntry;
      reason: "loader" | "version";
      detail: string;
    }[] = [];
    for (const mod of mods.data ?? []) {
      if (!mod.enabled) continue;
      if (mod.loaders && mod.loaders.length > 0 && loader !== "vanilla") {
        const compatible =
          mod.loaders.includes(loader) ||
          (loader === "quilt" && mod.loaders.includes("fabric"));
        if (!compatible) {
          result.push({ mod, reason: "loader", detail: mod.loaders.join(", ") });
          continue;
        }
      }
      const requirement = mod.minecraftRequirement?.trim();
      if (requirement && !requirementMatches(requirement, instance.gameVersion)) {
        result.push({ mod, reason: "version", detail: requirement });
      }
    }
    return result;
  }, [mods.data, instance.loader.type, instance.gameVersion]);

  async function addFiles() {
    if (!isTauri()) return;
    try {
      const picked = await open({
        multiple: true,
        directory: false,
        filters: [{ name: "Mods", extensions: ["jar"] }],
      });
      const files = Array.isArray(picked) ? picked : picked ? [picked] : [];
      if (files.length === 0) return;
      setBusy("add");
      const added = await api.addMods(instance.id, files);
      await mods.refetch();
      toast.success(`${t("common.success")}: ${added.length}`);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function toggle(mod: ModEntry, enabled: boolean) {
    try {
      await api.toggleMod(instance.id, mod.fileName, enabled);
      await mods.refetch();
    } catch (error) {
      toastError(t, error);
    }
  }

  function requestDelete(mod: ModEntry) {
    setHiddenMods((prev) => new Set(prev).add(mod.fileName));
    let undone = false;
    const timer = window.setTimeout(() => {
      deleteTimers.current.delete(mod.fileName);
      if (undone) return;
      void finalizeDelete(mod);
    }, 8000);
    deleteTimers.current.set(mod.fileName, timer);

    toast(t("common.deleted"), {
      description: mod.title,
      duration: 8000,
      action: {
        label: t("common.undo"),
        onClick: () => {
          undone = true;
          const pending = deleteTimers.current.get(mod.fileName);
          if (pending) window.clearTimeout(pending);
          deleteTimers.current.delete(mod.fileName);
          setHiddenMods((prev) => {
            const next = new Set(prev);
            next.delete(mod.fileName);
            return next;
          });
          toast.success(t("common.restored"));
        },
      },
    });
  }

  async function finalizeDelete(mod: ModEntry) {
    try {
      await api.deleteMod(instance.id, mod.fileName);
      await mods.refetch();
    } catch (error) {
      setHiddenMods((prev) => {
        const next = new Set(prev);
        next.delete(mod.fileName);
        return next;
      });
      toastError(t, error);
    }
  }

  async function checkUpdates() {
    setBusy("check");
    try {
      const result = await api.checkModUpdates(instance.id);
      setUpdates(result.updates);
      setWarnings(result.warnings);
      await updateState.refetch();
      if (result.updates.length === 0) {
        toast.success(t("detail.mods.noUpdates"));
      } else {
        toast.message(
          `${t("detail.mods.updatesFound")}: ${result.updates.length}`,
        );
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function updateOne(update: ModUpdate) {
    setBusy(update.fileName);
    try {
      await api.updateMod(instance.id, update);
      setUpdates((current) =>
        current ? current.filter((item) => item.fileName !== update.fileName) : current,
      );
      await mods.refetch();
      toast.success(t("detail.mods.updated"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function updateAll() {
    setBusy("all");
    try {
      const messages = await api.updateAllMods(instance.id);
      setUpdates([]);
      await mods.refetch();
      await updateState.refetch();
      toast.success(
        messages.length > 0
          ? `${t("detail.mods.updated")}: ${messages.length}`
          : t("detail.mods.noUpdates"),
      );
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function pickup(update: ModUpdate) {
    setBusy(update.fileName);
    try {
      const picked = await api.pickupDownloads({
        instanceId: instance.id,
        kind: "mod",
        expected: [update.newFileName],
      });
      await mods.refetch();
      if (picked.length > 0) {
        setUpdates((current) =>
          current ? current.filter((item) => item.fileName !== update.fileName) : current,
        );
        toast.success(t("common.success"));
      } else {
        toast.error(t("common.noResults"));
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("common.search")}
            className="pl-9"
          />
        </div>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onClick={() => void addFiles()} loading={busy === "add"}>
            <Plus className="h-4 w-4" />
            {t("detail.mods.add")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={openMigrate}
            disabled={!mods.data || mods.data.length === 0}
          >
            <ArrowRightLeft className="h-4 w-4" />
            {t("detail.mods.migrate")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={() => setBackupsOpen(true)}
          >
            <History className="h-4 w-4" />
            {t("detail.mods.backups")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={() => void checkUpdates()}
            loading={busy === "check"}
          >
            <RefreshCw className="h-4 w-4" />
            {t("detail.mods.checkUpdates")}
          </Button>
          {updates && updates.length > 0 ? (
            <Button size="sm" onClick={() => void updateAll()} loading={busy === "all"}>
              <Download className="h-4 w-4" />
              {t("detail.mods.updateAll")}
            </Button>
          ) : null}
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
        <Clock3 className="h-3.5 w-3.5" />
        <span>
          {lastChecked
            ? t("detail.mods.lastChecked", { time: formatDateTime(lastChecked) })
            : t("detail.mods.neverChecked")}
        </span>
        <Button
          variant="ghost"
          size="sm"
          className="h-7 px-2 text-[11px]"
          onClick={() => setHistoryOpen(true)}
        >
          <History className="h-3.5 w-3.5" />
          {t("detail.mods.updateHistory")}
        </Button>
      </div>

      {duplicateMods.length > 0 ? (
        <Card className="border-amber-500/30 bg-amber-500/[0.04]">
          <CardContent className="flex items-start gap-2.5 p-3">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
            <div className="min-w-0">
              <p className="text-xs font-medium text-amber-700 dark:text-amber-400">
                {t("detail.mods.duplicates", { count: duplicateMods.length })}
              </p>
              <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
                {duplicateMods
                  .map((group) => group[0]?.title || group[0]?.fileName)
                  .slice(0, 4)
                  .join(", ")}
              </p>
            </div>
          </CardContent>
        </Card>
      ) : null}

      {conflicts.length > 0 ? (
        <Card className="border-destructive/30 bg-destructive/[0.04]">
          <CardContent className="flex items-start gap-2.5 p-3">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
            <div className="min-w-0">
              <p className="text-xs font-medium text-destructive">
                {t("detail.mods.conflicts", { count: conflicts.length })}
              </p>
              <ul className="mt-1 space-y-0.5">
                {conflicts.slice(0, 6).map(({ mod, reason, detail }) => (
                  <li
                    key={mod.fileName}
                    className="truncate text-[11px] text-muted-foreground"
                  >
                    <span className="font-semibold text-foreground">
                      {mod.title}
                    </span>{" "}
                    —{" "}
                    {reason === "loader"
                      ? t("detail.mods.conflictLoader", {
                          expected: loaderLabel(instance.loader.type),
                        })
                      : t("detail.mods.conflictVersion", { range: detail })}
                  </li>
                ))}
              </ul>
              <p className="mt-1 text-[11px] text-muted-foreground">
                {t("detail.mods.conflictsHint")}
              </p>
            </div>
          </CardContent>
        </Card>
      ) : null}

      {updates && updates.length > 0 ? (
        <Card className="border-primary/25 bg-primary/[0.03]">
          <CardHeader className="pb-3">
            <CardTitle className="text-sm">
              {t("detail.mods.updatesFound")} · {updates.length}
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-2">
            {updates.map((update) => (
              <div
                key={update.fileName}
                className="flex flex-col gap-2 rounded-[20px] bg-card p-3 sm:flex-row sm:items-center"
              >
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium">{update.title}</p>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {update.currentVersion} → {update.newVersion}
                    {update.manual ? ` · ${t("detail.mods.manual")}` : ""}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => void pinUpdate(update)}
                    title={t("detail.mods.pinHint")}
                  >
                    <Pin className="h-3.5 w-3.5" />
                    {t("detail.mods.pinCurrent")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => void ignoreUpdate(update)}
                    title={t("detail.mods.ignoreUpdate")}
                  >
                    <EyeOff className="h-3.5 w-3.5" />
                    {t("detail.mods.ignoreUpdate")}
                  </Button>
                  {update.manual ? (
                    <>
                      {update.projectUrl ? (
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() =>
                            void api.openUrl(update.projectUrl!).catch((error) => toastError(t, error))
                          }
                        >
                          <ExternalLink className="h-3.5 w-3.5" />
                          {t("common.openSite")}
                        </Button>
                      ) : null}
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => void pickup(update)}
                        loading={busy === update.fileName}
                      >
                        <Upload className="h-3.5 w-3.5" />
                        {t("browse.project.pickup")}
                      </Button>
                    </>
                  ) : (
                    <Button
                      size="sm"
                      onClick={() => void updateOne(update)}
                      loading={busy === update.fileName}
                    >
                      <Download className="h-3.5 w-3.5" />
                      {t("browse.install")}
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </CardContent>
        </Card>
      ) : null}

      {warnings.length > 0 ? (
        <Card className="border-amber-500/30 bg-amber-500/5">
          <CardContent className="space-y-1 p-3">
            {warnings.map((warning, index) => (
              <p key={index} className="text-xs text-muted-foreground">
                {localizeWarning(t, warning)}
              </p>
            ))}
          </CardContent>
        </Card>
      ) : null}

      {mods.isPending ? (
        <p className="text-sm text-muted-foreground">{t("common.loading")}</p>
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={FileArchive}
          title={t("detail.mods.empty")}
          description={t("detail.mods.emptyDesc")}
          action={
            <Button variant="outline" onClick={() => void addFiles()}>
              <Plus className="h-4 w-4" />
              {t("detail.mods.add")}
            </Button>
          }
        />
      ) : (
        <div className="space-y-2">
          {filtered.map((mod, index) => (
            <Reveal
              key={mod.fileName}
              delay={Math.min(index * 40, 240)}
              className="flex items-center gap-3 rounded-[20px] bg-card p-3"
            >
              <ModIcon mod={mod} />
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{mod.title}</p>
                <p className="truncate text-[11px] text-muted-foreground">
                  {mod.fileName} · {formatBytes(mod.size)}
                  {mod.version ? ` · ${mod.version}` : ""}
                </p>
              </div>
              <div className="hidden shrink-0 items-center gap-1 sm:flex">
                {mod.source ? (
                  <Badge variant="outline" className="text-[10px]">
                    {mod.source === "curseforge" ? "CurseForge" : "Modrinth"}
                  </Badge>
                ) : null}
                {!mod.enabled ? (
                  <Badge variant="secondary" className="text-[10px]">
                    {t("common.disabled")}
                  </Badge>
                ) : null}
                {findPref(mod)?.pinnedVersion ? (
                  <Badge variant="outline" className="gap-1 text-[10px]">
                    <Pin className="h-2.5 w-2.5" />
                    {t("detail.mods.pinnedBadge")}
                  </Badge>
                ) : null}
              </div>
              <Switch
                checked={mod.enabled}
                onCheckedChange={(checked) => void toggle(mod, checked)}
                title={mod.enabled ? t("detail.mods.disable") : t("detail.mods.enable")}
              />
              <Button
                variant="ghost"
                size="icon-sm"
                className="text-muted-foreground"
                title={t("detail.mods.smartSettings")}
                onClick={() => openModSettings(mod)}
              >
                <Settings2 className="h-4 w-4" />
              </Button>
              <Button
                variant="ghost"
                size="icon-sm"
                className="text-muted-foreground hover:text-destructive"
                onClick={() => requestDelete(mod)}
              >
                <Trash2 className="h-4 w-4" />
              </Button>
            </Reveal>
          ))}
        </div>
      )}

      <Dialog open={migrateOpen} onOpenChange={setMigrateOpen}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>{t("detail.mods.migrateTitle")}</DialogTitle>
            <DialogDescription>{t("detail.mods.migrateDesc")}</DialogDescription>
          </DialogHeader>
          {compatibleTargets.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              {t("detail.mods.migrateNoTargets", {
                loader: loaderLabel(instance.loader.type),
              })}
            </p>
          ) : (
            <div className="space-y-4">
              <div className="space-y-1.5">
                <p className="text-xs font-medium text-muted-foreground">
                  {t("detail.mods.migrateTarget")}
                </p>
                <Select
                  value={migrateTarget}
                  onValueChange={(value) => {
                    setMigrateTarget(value);
                    setMigrateResult(null);
                  }}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {compatibleTargets.map((candidate) => (
                      <SelectItem key={candidate.id} value={candidate.id}>
                        {candidate.name} · {candidate.gameVersion} ·{" "}
                        {loaderLabel(candidate.loader.type)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div className="space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <label className="flex cursor-pointer items-center gap-2">
                    <Checkbox
                      checked={allMigrateSelected}
                      onCheckedChange={(checked) =>
                        setAllMigrateSelection(checked === true)
                      }
                    />
                    <span className="text-xs font-medium text-muted-foreground">
                      {t("detail.mods.migrateSelectAll")}
                    </span>
                  </label>
                  <span className="text-[11px] text-muted-foreground">
                    {t("detail.mods.migrateSelected", { count: migrateSelection.size })}
                  </span>
                </div>
                <div className="max-h-64 space-y-1 overflow-y-auto rounded-2xl bg-muted/40 p-1">
                  {(mods.data ?? []).map((mod) => {
                    const requirement = mod.minecraftRequirement?.trim();
                    const versionMismatch =
                      Boolean(requirement) &&
                      selectedTarget !== null &&
                      !requirementMatches(requirement!, selectedTarget.gameVersion);
                    return (
                      <label
                        key={mod.fileName}
                        className="flex cursor-pointer items-center gap-2.5 rounded-xl p-2 transition-colors hover:bg-accent/50"
                      >
                        <Checkbox
                          checked={migrateSelection.has(mod.fileName)}
                          onCheckedChange={(checked) =>
                            toggleMigrateSelection(mod.fileName, checked === true)
                          }
                        />
                        <ModIcon mod={mod} />
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-xs font-medium">{mod.title}</p>
                          <p className="truncate text-[11px] text-muted-foreground">
                            {mod.fileName}
                          </p>
                          {versionMismatch ? (
                            <p className="mt-0.5 text-[10px] leading-snug text-amber-600 dark:text-amber-400">
                              {t("detail.mods.migrateVersionAdapt", {
                                range: requirement ?? "",
                              })}
                            </p>
                          ) : null}
                        </div>
                        {!mod.enabled ? (
                          <Badge variant="secondary" className="text-[10px]">
                            {t("common.disabled")}
                          </Badge>
                        ) : null}
                      </label>
                    );
                  })}
                </div>
              </div>
              <div className="space-y-2">
                <p className="text-xs font-medium text-muted-foreground">
                  {t("detail.mods.migrateMode")}
                </p>
                <Segmented
                  value={migrateMove ? "move" : "copy"}
                  onChange={(value) => setMigrateMove(value === "move")}
                  size="sm"
                  options={[
                    {
                      value: "copy",
                      label: t("detail.mods.migrateModeCopy"),
                      icon: Copy,
                    },
                    {
                      value: "move",
                      label: t("detail.mods.migrateModeMove"),
                      icon: Scissors,
                    },
                  ]}
                />
                <p className="text-[11px] leading-snug text-muted-foreground">
                  {migrateMove
                    ? t("detail.mods.migrateMoveHint")
                    : t("detail.mods.migrateCopyHint")}
                </p>
              </div>
              <div className="space-y-2">
                <label className="flex cursor-pointer items-center gap-2.5 text-sm">
                  <Checkbox
                    checked={migrateOverwrite}
                    onCheckedChange={(checked) => setMigrateOverwrite(checked === true)}
                  />
                  <span>{t("detail.mods.migrateOverwrite")}</span>
                </label>
                <label className="flex cursor-pointer items-center gap-2.5 text-sm">
                  <Checkbox
                    checked={migrateDependencies}
                    onCheckedChange={(checked) => setMigrateDependencies(checked === true)}
                  />
                  <span>{t("detail.mods.migrateInstallDependencies")}</span>
                </label>
              </div>
              {migrateBusy ? (
                <p className="text-xs text-muted-foreground">
                  {t("detail.mods.migrateWorking")}
                </p>
              ) : null}
              {migrateResult ? (
                <div className="space-y-1.5 rounded-2xl bg-muted/50 p-3 text-[11px] text-muted-foreground">
                  <p>
                    {t("detail.mods.migrateDone", {
                      copied: migrateResult.copied.length,
                      replaced: migrateResult.replaced.length,
                      overwritten: migrateResult.overwritten.length,
                      unchanged: migrateResult.unchanged.length,
                    })}
                  </p>
                  {migrateResult.moved.length > 0 ? (
                    <p>
                      {t("detail.mods.migrateMoved", {
                        count: migrateResult.moved.length,
                      })}
                    </p>
                  ) : null}
                  {migrateResult.dependencies.length > 0 ? (
                    <div className="space-y-0.5">
                      <p>
                        {t("detail.mods.migrateDependencies", {
                          count: migrateResult.dependencies.length,
                        })}
                      </p>
                      <div className="max-h-28 space-y-0.5 overflow-y-auto rounded-xl bg-background/60 p-2">
                        {migrateResult.dependencies.map((item) => (
                          <p
                            key={`${item.sourceFile}-${item.projectId}-${item.versionId ?? ""}`}
                            className="truncate"
                          >
                            {item.title}
                            {item.version ? ` · ${item.version}` : ""} → {item.fileName}
                          </p>
                        ))}
                      </div>
                    </div>
                  ) : null}
                  {migrateResult.unresolvedDependencies.length > 0 ? (
                    <div className="space-y-1 text-amber-600 dark:text-amber-400">
                      <p>
                        {t("detail.mods.migrateUnresolvedDependencies", {
                          count: migrateResult.unresolvedDependencies.length,
                        })}
                      </p>
                      <div className="max-h-28 space-y-0.5 overflow-y-auto">
                        {migrateResult.unresolvedDependencies.map((item, index) => (
                          <p
                            key={`${item.sourceFile}-${item.title}-${index}`}
                            className="text-[11px]"
                          >
                            {item.title}: {migrationIssueLabel(item)}
                          </p>
                        ))}
                      </div>
                    </div>
                  ) : null}
                  {migrateResult.replaced.length > 0 ? (
                    <div className="max-h-28 space-y-0.5 overflow-y-auto rounded-xl bg-background/60 p-2">
                      {migrateResult.replaced.map((item) => (
                        <p key={item.sourceFile} className="truncate">
                          {item.title} · {item.fromVersion ?? "—"} → {item.toVersion ?? "—"}
                          {item.source === "curseforge"
                            ? " · CurseForge"
                            : item.source === "modrinth"
                              ? " · Modrinth"
                              : ""}
                        </p>
                      ))}
                    </div>
                  ) : null}
                  {migrateResult.conflicts.length > 0 ? (
                    <p className="text-amber-600 dark:text-amber-400">
                      {t("detail.mods.migrateConflicts", {
                        count: migrateResult.conflicts.length,
                      })}
                    </p>
                  ) : null}
                  {migrateResult.missing.length > 0 ? (
                    <p className="text-destructive">
                      {t("detail.mods.migrateMissing", { count: migrateResult.missing.length })}
                    </p>
                  ) : null}
                  {migrateResult.failed.length > 0 ? (
                    <p className="text-destructive">
                      {t("detail.mods.migrateFailed", { count: migrateResult.failed.length })}
                    </p>
                  ) : null}
                  {migrateResult.unavailable.length > 0 ? (
                    <div className="space-y-1 text-destructive">
                      <p>
                        {t("detail.mods.migrateUnavailable", {
                          count: migrateResult.unavailable.length,
                        })}
                      </p>
                      <div className="max-h-28 space-y-0.5 overflow-y-auto">
                        {migrateResult.unavailable.map((item) => (
                          <p key={item.sourceFile} className="text-[11px]">
                            {item.title}: {migrationIssueLabel(item)}
                          </p>
                        ))}
                      </div>
                    </div>
                  ) : null}
                  {migrateResult.warnings.length > 0 ? (
                    <div className="space-y-0.5">
                      <p>{t("detail.mods.migrateWarnings")}</p>
                      {migrateResult.warnings.map((warning, index) => (
                        <p key={`${index}-${warning}`}>
                          {localizeWarning(t, warning)}
                        </p>
                      ))}
                    </div>
                  ) : null}
                </div>
              ) : null}
            </div>
          )}
          <DialogFooter>
            <Button variant="outline" onClick={() => setMigrateOpen(false)}>
              {t("common.cancel")}
            </Button>
            {compatibleTargets.length > 0 ? (
              <Button
                onClick={() => void submitMigrate()}
                disabled={!migrateTarget || migrateSelection.size === 0}
                loading={migrateBusy}
              >
                {migrateMove ? (
                  <Scissors className="h-4 w-4" />
                ) : (
                  <Copy className="h-4 w-4" />
                )}
                {migrateMove
                  ? t("detail.mods.migrateActionMove")
                  : t("detail.mods.migrateActionCopy")}
              </Button>
            ) : null}
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={backupsOpen} onOpenChange={setBackupsOpen}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>{t("detail.mods.backupsTitle")}</DialogTitle>
            <DialogDescription>{t("detail.mods.backupsDesc")}</DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <p className="text-[11px] leading-snug text-muted-foreground">
              {t("detail.mods.backupsAutoHint")}
            </p>
            <Button
              variant="outline"
              size="sm"
              onClick={() => void createBackup()}
              loading={backupBusy === "create"}
              disabled={modCount === 0}
            >
              <PackagePlus className="h-3.5 w-3.5" />
              {t("detail.mods.backupCreate")}
            </Button>
          </div>
          <div className="max-h-72 space-y-1.5 overflow-y-auto rounded-2xl bg-muted/40 p-1.5">
            {backups.isPending ? (
              <p className="p-2 text-xs text-muted-foreground">{t("common.loading")}</p>
            ) : backupList.length === 0 ? (
              <p className="p-2 text-xs text-muted-foreground">
                {t("detail.mods.backupsEmpty")}
              </p>
            ) : (
              backupList.map((entry) => (
                <div
                  key={entry.fileName}
                  className="flex items-center gap-2.5 rounded-xl bg-card p-2.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <p className="truncate text-xs font-medium">
                        {backupReasonLabel(entry.reason)}
                      </p>
                      {entry.automatic ? (
                        <Badge variant="secondary" className="text-[10px]">
                          {t("detail.mods.backupAutomatic")}
                        </Badge>
                      ) : null}
                    </div>
                    <p className="truncate text-[11px] text-muted-foreground">
                      {formatDate(entry.createdAt)} · {formatBytes(entry.size)} ·{" "}
                      {t("detail.mods.backupModCount", { count: entry.modCount })}
                    </p>
                  </div>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => setRestoreBackupTarget(entry)}
                    disabled={backupBusy !== null}
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                    {t("detail.mods.backupRestore")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="text-muted-foreground hover:text-destructive"
                    onClick={() => setDeleteBackupTarget(entry)}
                    disabled={backupBusy !== null}
                  >
                    <Trash2 className="h-4 w-4" />
                  </Button>
                </div>
              ))
            )}
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setBackupsOpen(false)}>
              {t("common.close")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={historyOpen} onOpenChange={setHistoryOpen}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>{t("detail.mods.updateHistory")}</DialogTitle>
            <DialogDescription>
              {lastChecked
                ? t("detail.mods.lastChecked", { time: formatDateTime(lastChecked) })
                : t("detail.mods.neverChecked")}
            </DialogDescription>
          </DialogHeader>
          <div className="max-h-72 space-y-1.5 overflow-y-auto rounded-2xl bg-muted/40 p-1.5">
            {updateState.isPending ? (
              <p className="p-2 text-xs text-muted-foreground">{t("common.loading")}</p>
            ) : history.length === 0 ? (
              <p className="p-2 text-xs text-muted-foreground">
                {t("detail.mods.updateHistoryEmpty")}
              </p>
            ) : (
              history.map((entry) => (
                <div key={entry.id} className="rounded-xl bg-card p-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <p className="text-xs font-medium">
                      {entry.kind === "update_all"
                        ? t("detail.mods.historyUpdateAll")
                        : t("detail.mods.historyCheck")}
                    </p>
                    <span className="shrink-0 text-[11px] text-muted-foreground">
                      {formatDateTime(entry.checkedAt)}
                    </span>
                  </div>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    {t("detail.mods.historyFound", { found: entry.updatesFound })} ·{" "}
                    {t("detail.mods.historyUpdated", { updated: entry.updated })}
                  </p>
                </div>
              ))
            )}
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setHistoryOpen(false)}>
              {t("common.close")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!settingsMod}
        onOpenChange={(openState) => !openState && setSettingsMod(null)}
      >
        <DialogContent className="max-h-[85vh] max-w-lg overflow-y-auto">
          <DialogHeader>
            <DialogTitle>{t("detail.mods.smartSettings")}</DialogTitle>
            <DialogDescription>
              {settingsMod ? `${settingsMod.title} · ` : ""}
              {t("detail.mods.smartSettingsDesc")}
            </DialogDescription>
          </DialogHeader>
          {settingsMod ? (
            <div className="space-y-4">
              <div className="space-y-1.5">
                <p className="text-xs font-medium text-muted-foreground">
                  {t("detail.mods.channel")}
                </p>
                <Segmented
                  value={settingsChannel}
                  onChange={(value) =>
                    setSettingsChannel(value as "release" | "beta" | "alpha")
                  }
                  size="sm"
                  options={[
                    { value: "release", label: t("detail.mods.channelRelease") },
                    { value: "beta", label: t("detail.mods.channelBeta") },
                    { value: "alpha", label: t("detail.mods.channelAlpha") },
                  ]}
                />
                <p className="text-[11px] leading-snug text-muted-foreground">
                  {t("detail.mods.channelHint")}
                </p>
              </div>

              <div className="flex items-center justify-between gap-3 rounded-2xl bg-muted/40 p-3">
                <div className="min-w-0">
                  <p className="text-sm font-medium">
                    {t("detail.mods.pinCurrent")}
                    {settingsMod.version ? ` · ${settingsMod.version}` : ""}
                  </p>
                  <p className="text-[11px] leading-snug text-muted-foreground">
                    {t("detail.mods.pinHint")}
                  </p>
                </div>
                <Switch
                  checked={settingsPinned}
                  onCheckedChange={setSettingsPinned}
                />
              </div>

              {settingsPref?.ignoredVersion || settingsPref?.ignoredVersionId ? (
                <div className="flex items-center justify-between gap-2 rounded-2xl bg-muted/40 p-3">
                  <span className="min-w-0 truncate text-xs">
                    {t("detail.mods.ignoredVersion", {
                      version:
                        settingsPref.ignoredVersion ||
                        settingsPref.ignoredVersionId ||
                        "—",
                    })}
                  </span>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => void clearIgnoredVersion()}
                  >
                    {t("detail.mods.unignore")}
                  </Button>
                </div>
              ) : null}

              <div className="space-y-2">
                <p className="text-sm font-medium">{t("detail.mods.rollback")}</p>
                <p className="text-[11px] leading-snug text-muted-foreground">
                  {t("detail.mods.rollbackDesc")}
                </p>
                <div className="max-h-48 space-y-1.5 overflow-y-auto rounded-2xl bg-muted/40 p-1.5">
                  {versions.isPending ? (
                    <p className="p-2 text-xs text-muted-foreground">
                      {t("detail.mods.rollbackLoading")}
                    </p>
                  ) : (versions.data ?? []).length === 0 ? (
                    <p className="p-2 text-xs text-muted-foreground">
                      {t("detail.mods.rollbackEmpty")}
                    </p>
                  ) : (
                    (versions.data ?? []).map((entry) => {
                      const isCurrent =
                        (!!settingsMod.installedVersionId &&
                          entry.versionId === settingsMod.installedVersionId) ||
                        (!!settingsMod.version &&
                          entry.versionTitle === settingsMod.version);
                      return (
                        <div
                          key={`${entry.backupFileName}:${entry.modFileName}`}
                          className="flex items-center gap-2 rounded-xl bg-card p-2.5"
                        >
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-1.5">
                              <p className="truncate text-xs font-medium">
                                {entry.versionTitle || entry.modFileName}
                              </p>
                              {isCurrent ? (
                                <Badge variant="secondary" className="text-[10px]">
                                  {t("detail.mods.rollbackCurrent")}
                                </Badge>
                              ) : null}
                              {entry.automatic ? (
                                <Badge variant="outline" className="text-[10px]">
                                  {t("detail.mods.backupAutomatic")}
                                </Badge>
                              ) : null}
                            </div>
                            <p className="truncate text-[11px] text-muted-foreground">
                              {formatDate(entry.backupCreatedAt)} ·{" "}
                              {backupReasonLabel(entry.reason)}
                              {entry.modFileName !== entry.versionTitle
                                ? ` · ${entry.modFileName}`
                                : ""}
                            </p>
                          </div>
                          <Button
                            variant="outline"
                            size="sm"
                            loading={backupBusy === entry.backupFileName}
                            disabled={running || backupBusy !== null}
                            onClick={() => void rollbackVersion(entry)}
                          >
                            <RotateCcw className="h-3.5 w-3.5" />
                            {t("detail.mods.rollbackButton")}
                          </Button>
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            </div>
          ) : null}
          <DialogFooter>
            <Button variant="outline" onClick={() => setSettingsMod(null)}>
              {t("common.cancel")}
            </Button>
            <Button onClick={() => void saveModSettings()}>
              {t("common.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <ConfirmDialog
        open={!!restoreBackupTarget}
        onOpenChange={(open) => {
          if (!open) setRestoreBackupTarget(null);
        }}
        title={t("detail.mods.backupRestoreConfirm")}
        description={t("detail.mods.backupRestoreDesc")}
        confirmLabel={t("detail.mods.backupRestore")}
        cancelLabel={t("common.cancel")}
        loading={!!restoreBackupTarget && backupBusy === restoreBackupTarget.fileName}
        onConfirm={() => void restoreBackup()}
      />
      <ConfirmDialog
        open={!!deleteBackupTarget}
        onOpenChange={(open) => {
          if (!open) setDeleteBackupTarget(null);
        }}
        title={t("detail.mods.backupDeleteConfirm")}
        description={t("detail.mods.backupDeleteDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={!!deleteBackupTarget && backupBusy === deleteBackupTarget.fileName}
        onConfirm={() => void removeBackup()}
      />
    </div>
  );
}

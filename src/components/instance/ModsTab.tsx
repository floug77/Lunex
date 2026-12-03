import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Download,
  ExternalLink,
  FileArchive,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  Upload,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { EmptyState } from "@/components/common/EmptyState";
import { Reveal } from "@/components/common/Reveal";
import { api, isTauri } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatBytes, loaderLabel } from "@/lib/format";
import { useImageSrc } from "@/lib/useImage";
import type { Instance, ModEntry, ModUpdate } from "@/types";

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
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [hiddenMods, setHiddenMods] = useState<Set<string>>(() => new Set());
  const deleteTimers = useRef<Map<string, number>>(new Map());
  const [updates, setUpdates] = useState<ModUpdate[] | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);

  const mods = useQuery({
    queryKey: ["mods", instance.id],
    queryFn: () => api.listMods(instance.id),
  });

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
                <div className="flex items-center gap-1.5">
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
                {warning}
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
              </div>
              <Switch
                checked={mod.enabled}
                onCheckedChange={(checked) => void toggle(mod, checked)}
                title={mod.enabled ? t("detail.mods.disable") : t("detail.mods.enable")}
              />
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
    </div>
  );
}

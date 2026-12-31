import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Download,
  FileWarning,
  Gauge,
  ImagePlus,
  Loader2,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
  Upload,
  Wrench,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { InstanceIcon } from "@/components/common/InstanceIcon";
import { api, isTauri } from "@/lib/api";
import { localizeSkipped } from "@/lib/backendText";
import { toastError } from "@/lib/errors";
import { loaderLabel } from "@/lib/format";
import { clearImageCache } from "@/lib/useImage";
import { clamp } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import type { Instance } from "@/types";

const LOADERS = ["vanilla", "fabric", "quilt", "forge", "neoforge"] as const;

interface Props {
  instance: Instance;
  onDeleted: () => void;
}

export function InstanceSettingsTab({ instance, onDeleted }: Props) {
  const { t } = useTranslation();
  const system = useAppStore((state) => state.system);
  const groups = useAppStore((state) => state.groups);
  const patchInstance = useAppStore((state) => state.patchInstance);
  const removeInstance = useAppStore((state) => state.removeInstance);
  const settings = instance.settings;

  const maxAllowed = Math.max(2048, Math.floor((system?.totalMemoryMb ?? 8192) / 512) * 512);
  const isVanilla = !instance.loader.type || instance.loader.type === "vanilla";
  const [name, setName] = useState(instance.name);
  const [group, setGroup] = useState(instance.group ?? "");
  const [minMemory, setMinMemory] = useState(settings.memoryMinMb);
  const [maxMemory, setMaxMemory] = useState(settings.memoryMaxMb);
  const [javaPath, setJavaPath] = useState(settings.javaPath);
  const [jvmArgs, setJvmArgs] = useState(settings.jvmArgs);
  const [gameArgs, setGameArgs] = useState(settings.gameArgs);
  const [width, setWidth] = useState(settings.width);
  const [height, setHeight] = useState(settings.height);
  const [fullscreen, setFullscreen] = useState(settings.fullscreen);
  const [preLaunch, setPreLaunch] = useState(settings.preLaunch);
  const [postLaunch, setPostLaunch] = useState(settings.postLaunch);
  const [preset, setPreset] = useState(settings.performancePreset || "balanced");
  const [autoBackup, setAutoBackup] = useState(settings.autoBackupSaves ?? false);
  const [backupKeep, setBackupKeep] = useState(settings.backupKeep ?? 10);
  const [busy, setBusy] = useState(false);
  const [perfBusy, setPerfBusy] = useState(false);
  const [repairBusy, setRepairBusy] = useState(false);
  const [reportBusy, setReportBusy] = useState(false);
  const [loaderOpen, setLoaderOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);

  useEffect(() => {
    setName(instance.name);
    setGroup(instance.group ?? "");
    setMinMemory(instance.settings.memoryMinMb);
    setMaxMemory(instance.settings.memoryMaxMb);
    setJavaPath(instance.settings.javaPath);
    setJvmArgs(instance.settings.jvmArgs);
    setGameArgs(instance.settings.gameArgs);
    setWidth(instance.settings.width);
    setHeight(instance.settings.height);
    setFullscreen(instance.settings.fullscreen);
    setPreLaunch(instance.settings.preLaunch);
    setPostLaunch(instance.settings.postLaunch);
    setPreset(instance.settings.performancePreset || "balanced");
    setAutoBackup(instance.settings.autoBackupSaves ?? false);
    setBackupKeep(instance.settings.backupKeep ?? 10);
  }, [instance]);

  async function saveSettings() {
    setBusy(true);
    try {
      const updated = await api.updateInstance({
        ...instance,
        name: name.trim() || instance.name,
        group: group.trim() || null,
        settings: {
          ...instance.settings,
          memoryMinMb: Math.min(minMemory, maxMemory),
          memoryMaxMb: maxMemory,
          javaPath,
          jvmArgs,
          gameArgs,
          width: Math.max(320, width),
          height: Math.max(240, height),
          fullscreen,
          preLaunch,
          postLaunch,
          performancePreset: preset,
          autoBackupSaves: autoBackup,
          backupKeep: Math.max(1, Math.min(50, backupKeep)),
        },
      });
      patchInstance(updated);
      toast.success(t("detail.settings.saved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function chooseIcon() {
    if (!isTauri()) return;
    try {
      const picked = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
      });
      if (typeof picked !== "string") return;
      const updated = await api.setInstanceIcon(instance.id, picked);
      clearImageCache();
      patchInstance(updated);
      toast.success(t("common.success"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function chooseJava() {
    if (!isTauri()) return;
    try {
      const picked = await open({ multiple: false, directory: false });
      if (typeof picked === "string") setJavaPath(picked);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function installPerfMods() {
    if (perfBusy) return;
    setPerfBusy(true);
    try {
      const outcome = await api.installPerformanceMods(instance.id);
      if (outcome.installed.length > 0) {
        toast.success(
          t("detail.settings.perfModsInstalled", {
            count: outcome.installed.length,
          }),
          {
            description: outcome.installed
              .map((item) => item.title)
              .slice(0, 6)
              .join(", "),
          },
        );
      }
      if (outcome.skipped.length > 0) {
        toast.message(
          t("detail.settings.perfModsSkipped", {
            count: outcome.skipped.length,
          }),
          {
            description: outcome.skipped
              .slice(0, 3)
              .map((item) => localizeSkipped(t, item))
              .join("\n"),
          },
        );
      }
      if (outcome.installed.length === 0 && outcome.skipped.length === 0) {
        toast.success(t("common.success"));
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setPerfBusy(false);
    }
  }

  async function repair() {
    if (repairBusy) return;
    setRepairBusy(true);
    try {
      const result = await api.repairInstance(instance.id);
      toast.success(t("detail.settings.repaired"), {
        description: `Minecraft ${result.versionId}`,
      });
    } catch (error) {
      toastError(t, error);
    } finally {
      setRepairBusy(false);
    }
  }

  async function saveCrashReport() {
    if (!isTauri() || reportBusy) return;
    try {
      const destination = await save({
        defaultPath: `lunex-report-${instance.name.replace(/[\\/:*?"<>|]/g, "_")}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (!destination) return;
      setReportBusy(true);
      await api.exportCrashReport(instance.id, destination);
      toast.success(t("detail.settings.reportSaved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setReportBusy(false);
    }
  }

  async function exportPack(format: "mrpack" | "curseforge") {
    if (!isTauri()) return;
    try {
      const destination = await save({
        defaultPath:
          format === "mrpack"
            ? `${instance.name.replace(/[\\/:*?"<>|]/g, "_")}.mrpack`
            : `${instance.name.replace(/[\\/:*?"<>|]/g, "_")}.zip`,
        filters:
          format === "mrpack"
            ? [{ name: "Modrinth modpack", extensions: ["mrpack"] }]
            : [{ name: "CurseForge modpack", extensions: ["zip"] }],
      });
      if (!destination) return;
      setBusy(true);
      await api.exportModpack(instance.id, format, destination);
      toast.success(t("detail.settings.exported"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    setBusy(true);
    try {
      await api.deleteInstance(instance.id);
      removeInstance(instance.id);
      toast.success(t("instances.deleted"));
      onDeleted();
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm text-muted-foreground">{t("detail.tab.settings")}</p>
        <Button loading={busy} onClick={() => void saveSettings()}>
          <Save className="h-4 w-4" />
          {t("detail.settings.save")}
        </Button>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.general")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex items-center gap-3">
            <InstanceIcon instance={instance} className="h-14 w-14" iconClassName="h-6 w-6" />
            <div>
              <p className="text-sm font-medium">{t("detail.settings.icon")}</p>
              <Button
                variant="outline"
                size="sm"
                className="mt-1.5"
                onClick={() => void chooseIcon()}
              >
                <ImagePlus className="h-3.5 w-3.5" />
                {t("detail.settings.changeIcon")}
              </Button>
            </div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="settings-name">{t("detail.settings.name")}</Label>
              <Input
                id="settings-name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                maxLength={64}
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="settings-group">{t("detail.settings.group")}</Label>
              <Input
                id="settings-group"
                value={group}
                onChange={(event) => setGroup(event.target.value)}
                list="settings-groups"
              />
              <datalist id="settings-groups">
                {groups.map((item) => (
                  <option key={item} value={item} />
                ))}
              </datalist>
            </div>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.memory")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.settings.minMemory")}</Label>
              <span className="text-muted-foreground">{minMemory} {t("common.mb")}</span>
            </div>
            <Slider
              value={[minMemory]}
              min={512}
              max={maxAllowed}
              step={256}
              onValueChange={(value) => setMinMemory(value[0] ?? 512)}
            />
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.settings.maxMemory")}</Label>
              <span className="text-muted-foreground">{maxMemory} {t("common.mb")}</span>
            </div>
            <Slider
              value={[maxMemory]}
              min={1024}
              max={maxAllowed}
              step={512}
              onValueChange={(value) => {
                const next = value[0] ?? 4096;
                setMaxMemory(next);
                if (minMemory > next) setMinMemory(next);
              }}
            />
          </div>
          <p className="text-[11px] text-muted-foreground">
            {t("detail.settings.recommendedMemory", {
              min: isVanilla ? 2048 : 4096,
              max: isVanilla ? 4096 : 8192,
            })}
          </p>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex-row items-center justify-between space-y-0">
          <CardTitle>{t("detail.settings.performance")}</CardTitle>
          <Gauge className="h-4 w-4 text-muted-foreground" />
        </CardHeader>
        <CardContent className="space-y-4">
          <p className="text-xs text-muted-foreground">
            {t("detail.settings.performanceHint")}
          </p>

          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
              <Label>{t("detail.settings.preset")}</Label>
              <Select value={preset} onValueChange={setPreset}>
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="balanced">
                    {t("detail.settings.preset.balanced")}
                  </SelectItem>
                  <SelectItem value="aggressive">
                    {t("detail.settings.preset.aggressive")}
                  </SelectItem>
                  <SelectItem value="none">
                    {t("detail.settings.preset.none")}
                  </SelectItem>
                </SelectContent>
              </Select>
              <p className="text-[11px] text-muted-foreground">
                {t(`detail.settings.preset.${preset}Desc`)}
              </p>
            </div>

            <div className="space-y-2">
              <Label>{t("detail.settings.perfMods")}</Label>
              {isVanilla ? (
                <p className="rounded-lg border border-border/70 bg-muted/30 p-2.5 text-[11px] leading-4 text-muted-foreground">
                  {t("detail.settings.perfModsVanilla")}
                </p>
              ) : (
                <>
                  <Button
                    variant="outline"
                    className="w-full justify-start"
                    loading={perfBusy}
                    onClick={() => void installPerfMods()}
                  >
                    <Download className="h-4 w-4" />
                    {t("detail.settings.installPerfMods")}
                  </Button>
                  <p className="text-[11px] text-muted-foreground">
                    {t("detail.settings.perfModsHint")}
                  </p>
                </>
              )}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-4 rounded-lg border border-border/70 bg-muted/20 p-3">
            <div className="flex min-w-0 flex-1 items-center gap-2.5">
              <ShieldCheck className="h-4 w-4 shrink-0 text-muted-foreground" />
              <div className="min-w-0">
                <p className="text-sm font-medium">
                  {t("detail.settings.autoBackup")}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  {t("detail.settings.autoBackupHint")}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <Switch checked={autoBackup} onCheckedChange={setAutoBackup} />
              <Label htmlFor="backup-keep" className="text-xs font-normal">
                {t("detail.settings.backupKeep")}
              </Label>
              <Input
                id="backup-keep"
                type="number"
                min={1}
                max={50}
                value={backupKeep}
                disabled={!autoBackup}
                onChange={(event) =>
                  setBackupKeep(Math.max(1, Number(event.target.value) || 1))
                }
                className="h-9 w-20"
              />
            </div>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.java")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          <Label htmlFor="settings-java">{t("detail.settings.javaPath")}</Label>
          <div className="flex gap-2">
            <Input
              id="settings-java"
              value={javaPath}
              onChange={(event) => setJavaPath(event.target.value)}
              placeholder={t("detail.settings.javaPlaceholder")}
              className="font-mono text-xs"
            />
            <Button variant="outline" onClick={() => void chooseJava()}>
              {t("settings.browse")}
            </Button>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.loader")}</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Badge variant="secondary">{instance.gameVersion}</Badge>
            <Badge variant="outline">
              {instance.loader.type}
              {instance.loader.version ? ` ${instance.loader.version}` : ""}
            </Badge>
          </div>
          <Button variant="outline" size="sm" onClick={() => setLoaderOpen(true)}>
            <RefreshCw className="h-3.5 w-3.5" />
            {t("detail.settings.changeLoader")}
          </Button>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.hooks")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="jvm-args">{t("detail.settings.jvmArgs")}</Label>
              <Textarea
                id="jvm-args"
                value={jvmArgs}
                onChange={(event) => setJvmArgs(event.target.value)}
                className="min-h-[64px] font-mono text-xs"
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="game-args">{t("detail.settings.gameArgs")}</Label>
              <Textarea
                id="game-args"
                value={gameArgs}
                onChange={(event) => setGameArgs(event.target.value)}
                className="min-h-[64px] font-mono text-xs"
              />
            </div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="pre-launch">{t("detail.settings.preLaunch")}</Label>
              <Input
                id="pre-launch"
                value={preLaunch}
                onChange={(event) => setPreLaunch(event.target.value)}
                className="font-mono text-xs"
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="post-launch">{t("detail.settings.postLaunch")}</Label>
              <Input
                id="post-launch"
                value={postLaunch}
                onChange={(event) => setPostLaunch(event.target.value)}
                className="font-mono text-xs"
              />
            </div>
          </div>

          <div className="space-y-2">
            <Label>{t("detail.settings.resolution")}</Label>
            <div className="flex items-center gap-2">
              <Input
                type="number"
                value={width}
                onChange={(event) => setWidth(Number(event.target.value))}
                className="w-28"
                min={320}
              />
              <span className="text-muted-foreground">×</span>
              <Input
                type="number"
                value={height}
                onChange={(event) => setHeight(Number(event.target.value))}
                className="w-28"
                min={240}
              />
              <div className="ml-auto flex items-center gap-2">
                <Label htmlFor="fullscreen" className="font-normal">
                  {t("detail.settings.fullscreen")}
                </Label>
                <Switch id="fullscreen" checked={fullscreen} onCheckedChange={setFullscreen} />
              </div>
            </div>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.maintenance")}</CardTitle>
        </CardHeader>
        <CardContent className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5 rounded-lg border border-border/70 bg-muted/20 p-3">
            <p className="text-sm font-medium">{t("detail.settings.repair")}</p>
            <p className="text-[11px] leading-4 text-muted-foreground">
              {t("detail.settings.repairHint")}
            </p>
            <Button
              variant="outline"
              size="sm"
              className="mt-1"
              loading={repairBusy}
              onClick={() => void repair()}
            >
              <Wrench className="h-3.5 w-3.5" />
              {t("detail.settings.repair")}
            </Button>
          </div>
          <div className="space-y-1.5 rounded-lg border border-border/70 bg-muted/20 p-3">
            <p className="text-sm font-medium">{t("detail.settings.crashReport")}</p>
            <p className="text-[11px] leading-4 text-muted-foreground">
              {t("detail.settings.crashReportHint")}
            </p>
            <Button
              variant="outline"
              size="sm"
              className="mt-1"
              loading={reportBusy}
              onClick={() => void saveCrashReport()}
            >
              <FileWarning className="h-3.5 w-3.5" />
              {t("detail.settings.crashReport")}
            </Button>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t("detail.settings.export")}</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => void exportPack("mrpack")}>
            <Upload className="h-4 w-4" />
            {t("detail.settings.exportMrpack")}
          </Button>
          <Button variant="outline" onClick={() => void exportPack("curseforge")}>
            <Upload className="h-4 w-4" />
            {t("detail.settings.exportCf")}
          </Button>
        </CardContent>
      </Card>

      <Card className="border-destructive/30">
        <CardHeader>
          <CardTitle className="text-destructive">{t("detail.settings.danger")}</CardTitle>
        </CardHeader>
        <CardContent>
          <Button variant="destructive" onClick={() => setDeleteOpen(true)}>
            <Trash2 className="h-4 w-4" />
            {t("detail.delete")}
          </Button>
        </CardContent>
      </Card>

      <LoaderDialog
        instance={instance}
        open={loaderOpen}
        onOpenChange={setLoaderOpen}
        onChanged={(updated) => {
          patchInstance(updated);
          toast.success(t("common.success"));
        }}
      />

      <ConfirmDialog
        open={deleteOpen}
        onOpenChange={setDeleteOpen}
        title={t("instances.deleteTitle")}
        description={t("instances.deleteDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy}
        onConfirm={() => void remove()}
      />
    </div>
  );
}

function LoaderDialog({
  instance,
  open: isOpen,
  onOpenChange,
  onChanged,
}: {
  instance: Instance;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onChanged: (instance: Instance) => void;
}) {
  const { t } = useTranslation();
  const settings = useAppStore((state) => state.settings);
  const [gameVersion, setGameVersion] = useState(instance.gameVersion);
  const [kind, setKind] = useState(instance.loader.type || "vanilla");
  const [version, setVersion] = useState(instance.loader.version);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!isOpen) return;
    setGameVersion(instance.gameVersion);
    setKind(instance.loader.type || "vanilla");
    setVersion(instance.loader.version);
  }, [isOpen, instance]);

  const manifest = useQuery({
    queryKey: ["version-manifest"],
    queryFn: api.getVersionManifest,
    staleTime: 10 * 60_000,
    enabled: isOpen,
  });

  const versions = useMemo(
    () =>
      (manifest.data?.versions ?? []).filter((item) => {
        if (item.type === "release") return true;
        if (item.type === "snapshot") return !!settings?.showSnapshots;
        return !!settings?.showOldVersions;
      }),
    [manifest.data, settings?.showSnapshots, settings?.showOldVersions],
  );

  const loaderVersions = useQuery({
    queryKey: ["loader-versions", kind, gameVersion],
    queryFn: () => api.getLoaderVersions(kind, gameVersion),
    enabled: isOpen && kind !== "vanilla" && !!gameVersion,
    staleTime: 5 * 60_000,
  });

  useEffect(() => {
    if (kind === "vanilla") {
      setVersion("");
      return;
    }
    const list = loaderVersions.data;
    if (!list) return;
    setVersion((current) =>
      list.some((item) => item.version === current)
        ? current
        : (list.find((item) => item.stable)?.version ?? list[0]?.version ?? ""),
    );
  }, [kind, loaderVersions.data]);

  async function apply() {
    setBusy(true);
    try {
      const updated = await api.setInstanceLoader({
        instanceId: instance.id,
        loaderKind: kind,
        loaderVersion: kind === "vanilla" ? "" : version,
        gameVersion,
      });
      onChanged(updated);
      onOpenChange(false);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={isOpen} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>{t("detail.settings.changeLoader")}</DialogTitle>
        </DialogHeader>
        <div className="space-y-3">
          <div className="space-y-2">
            <Label>{t("instances.versionLabel")}</Label>
            <Select
              value={gameVersion}
              onValueChange={(value) => {
                setGameVersion(value);
                setVersion("");
              }}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {versions.map((item) => (
                  <SelectItem key={item.id} value={item.id}>
                    {item.id}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="space-y-2">
            <Label>{t("instances.loaderLabel")}</Label>
            <Select
              value={kind}
              onValueChange={(value) => {
                setKind(value);
                setVersion("");
              }}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {LOADERS.map((loader) => (
                  <SelectItem key={loader} value={loader}>
                    {loaderLabel(loader)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          {kind !== "vanilla" ? (
            <div className="space-y-2">
              <Label>{t("instances.loaderVersionLabel")}</Label>
              <Select value={version} onValueChange={setVersion} disabled={loaderVersions.isFetching}>
                <SelectTrigger>
                  <SelectValue
                    placeholder={
                      loaderVersions.isFetching
                        ? t("common.loading")
                        : t("instances.loaderVersionPlaceholder")
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {(loaderVersions.data ?? []).map((item) => (
                    <SelectItem key={item.version} value={item.version}>
                      {item.version}
                      {item.stable ? "" : ` · ${t("common.beta")}`}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          ) : null}
          {busy ? (
            <p className="flex items-center gap-2 text-xs text-muted-foreground">
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              {t("common.loading")}
            </p>
          ) : null}
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button
            loading={busy}
            disabled={
              !gameVersion ||
              (kind !== "vanilla" && !version) ||
              (kind === instance.loader.type &&
                version === instance.loader.version &&
                gameVersion === instance.gameVersion)
            }
            onClick={() => void apply()}
          >
            {t("common.apply")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

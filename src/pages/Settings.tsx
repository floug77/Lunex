import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  Check,
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  HardDrive,
  Languages,
  Loader2,
  Monitor,
  Music2,
  Moon,
  Palette,
  RefreshCw,
  Save,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Sun,
  Trash2,
  Wrench,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Segmented } from "@/components/ui/segmented";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { PageHeader } from "@/components/common/PageHeader";
import { Loading } from "@/components/common/Loading";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { api, isTauri } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatBytes } from "@/lib/format";
import { clamp, cn } from "@/lib/utils";
import { useRetainedValue } from "@/lib/useRetainedValue";
import { useAppStore } from "@/stores/app";
import type { AppRelease, IntegrityReport, Settings, UpdateInfo } from "@/types";

const LANGUAGES = [
  { value: "ru", label: "Русский" },
  { value: "en", label: "English" },
];

const THEMES = [
  { value: "light", key: "settings.theme.light", icon: Sun },
  { value: "dark", key: "settings.theme.dark", icon: Moon },
  { value: "system", key: "settings.theme.systemShort", icon: Monitor },
] as const;

const ACCENTS = [
  { value: "green", dot: "bg-emerald-500", key: "settings.accent.green" },
  { value: "blue", dot: "bg-blue-500", key: "settings.accent.blue" },
  { value: "sky", dot: "bg-sky-500", key: "settings.accent.sky" },
  { value: "yellow", dot: "bg-yellow-400", key: "settings.accent.yellow" },
  { value: "orange", dot: "bg-orange-500", key: "settings.accent.orange" },
  { value: "red", dot: "bg-red-500", key: "settings.accent.red" },
  { value: "gray", dot: "bg-slate-500", key: "settings.accent.gray" },
] as const;

const PALETTE_COLORS = [
  "#16a34a",
  "#2563eb",
  "#0891b2",
  "#0d9488",
  "#65a30d",
  "#eab308",
  "#ea580c",
  "#dc2626",
  "#db2777",
  "#9333ea",
  "#4f46e5",
  "#0ea5e9",
] as const;

const UI_SCALES = [
  { value: "small", key: "settings.uiScale.small" },
  { value: "normal", key: "settings.uiScale.normal" },
  { value: "large", key: "settings.uiScale.large" },
] as const;

const START_PAGES = [
  { value: "home", key: "settings.startPage.home" },
  { value: "instances", key: "settings.startPage.instances" },
  { value: "browse", key: "settings.startPage.browse" },
] as const;

const UPDATE_CHANNELS = [
  { value: "stable", key: "settings.channel.stable" },
  { value: "beta", key: "settings.channel.beta" },
] as const;

const MEDIA_POSITIONS = [
  { value: "sidebar", key: "settings.musicPosition.sidebar" },
  { value: "corner", key: "settings.musicPosition.corner" },
  { value: "off", key: "settings.musicPosition.off" },
] as const;

function releaseDate(release: AppRelease): string {
  if (!release.publishedAt) return "";
  const date = new Date(release.publishedAt);
  return Number.isNaN(date.getTime()) ? "" : date.toLocaleDateString();
}

const SETTINGS_SECTIONS = [
  { id: "appearance", key: "settings.appearance" },
  { id: "behavior", key: "settings.behavior" },
  { id: "media", key: "settings.media" },
  { id: "data", key: "settings.data" },
  { id: "memory", key: "settings.memory" },
  { id: "java", key: "settings.java" },
  { id: "downloads", key: "settings.downloads" },
  { id: "api", key: "settings.api" },
  { id: "maintenance", key: "settings.maintenance" },
  { id: "about", key: "settings.about" },
] as const;

export default function SettingsPage() {
  const { t } = useTranslation();
  const settings = useAppStore((state) => state.settings);
  const system = useAppStore((state) => state.system);
  const setSettings = useAppStore((state) => state.setSettings);
  const reload = useAppStore((state) => state.reload);

  const [form, setForm] = useState<Settings | null>(settings);
  const formRef = useRef<Settings | null>(settings);
  const [saving, setSaving] = useState(false);
  const [moveData, setMoveData] = useState(false);
  const [downloadingJava, setDownloadingJava] = useState<number | null>(null);
  const [integrity, setIntegrity] = useState<IntegrityReport | null>(null);
  const [integrityBusy, setIntegrityBusy] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);
  const [versionsOpen, setVersionsOpen] = useState(false);
  const [pendingVersion, setPendingVersion] = useState<string | null>(null);
  const shownPendingVersion = useRetainedValue(pendingVersion);
  const [installingVersion, setInstallingVersion] = useState<string | null>(null);
  const [diagnosticsBusy, setDiagnosticsBusy] = useState(false);
  const [settingsQuery, setSettingsQuery] = useState("");
  const [backupBusy, setBackupBusy] = useState(false);
  const [restoreBusy, setRestoreBusy] = useState(false);

  const maxAllowed = useMemo(
    () => Math.max(2048, Math.floor((system?.totalMemoryMb ?? 8192) / 512) * 512),
    [system?.totalMemoryMb],
  );

  const javaList = useQuery({
    queryKey: ["java-list"],
    queryFn: api.listJava,
    staleTime: 60_000,
  });

  const runtimeJava = useQuery({
    queryKey: ["runtime-java"],
    queryFn: api.listRuntimeJava,
    staleTime: 30_000,
  });

  const keyring = useQuery({
    queryKey: ["keyring-available"],
    queryFn: api.keyringAvailable,
    staleTime: 5 * 60_000,
  });

  const releases = useQuery({
    queryKey: ["app-releases"],
    queryFn: api.listAppReleases,
    enabled: versionsOpen,
    staleTime: 60_000,
    retry: 1,
  });

  useEffect(() => {
    if (settings) {
      formRef.current = settings;
      setForm(settings);
    }
  }, [settings]);

  useEffect(() => {
    if (!settings?.autoUpdateLauncher) return;
    void checkUpdate();
  }, []);

  if (!form) return <Loading />;

  function patchLocal(patch: Partial<Settings>) {
    setForm((current) => {
      const next = current ? { ...current, ...patch } : current;
      formRef.current = next;
      return next;
    });
  }

  async function commit(patch: Partial<Settings>) {
    const base = formRef.current ?? form;
    if (!base) return;
    const next: Settings = { ...base, ...patch };
    formRef.current = next;
    setForm(next);
    setSaving(true);
    try {
      const saved = await api.saveSettings(next);
      setSettings(saved);
    } catch (error) {
      toastError(t, error);
    } finally {
      setSaving(false);
    }
  }

  async function saveAll() {
    if (!form) return;
    setSaving(true);
    try {
      const saved = await api.saveSettings(form);
      setSettings(saved);
      toast.success(t("settings.saved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setSaving(false);
    }
  }

  async function changeDataDir() {
    if (!isTauri() || !form) return;
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked !== "string") return;
      const saved = await api.setDataDir(picked, moveData);
      setSettings(saved);
      setForm(saved);
      await reload();
      toast.success(t("settings.moved"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function clearCache() {
    try {
      const bytes = await api.clearCache();
      toast.success(`${t("settings.cacheCleared")} · ${formatBytes(bytes)}`);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function checkIntegrity() {
    setIntegrityBusy(true);
    try {
      const report = await api.checkIntegrity();
      setIntegrity(report);
      if (report.broken.length === 0) toast.success(t("settings.noBroken"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setIntegrityBusy(false);
    }
  }

  async function checkUpdate() {
    setUpdateBusy(true);
    try {
      const info = await api.checkAppUpdate();
      setUpdateInfo(info);
    } catch (error) {
      toastError(t, error);
    } finally {
      setUpdateBusy(false);
    }
  }

  async function exportDiagnostics() {
    if (!isTauri()) return;
    try {
      const destination = await saveDialog({
        defaultPath: `lunex-diagnostics-${new Date()
          .toISOString()
          .slice(0, 19)
          .replace(/[:T]/g, "-")}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (!destination) return;
      setDiagnosticsBusy(true);
      await api.exportDiagnostics(destination);
      toast.success(t("settings.diagnosticsSaved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setDiagnosticsBusy(false);
    }
  }

  async function installUpdate() {
    setUpdateBusy(true);
    try {
      await api.installAppUpdate();
      toast.success(t("settings.installUpdate"));
      try {
        await relaunch();
      } catch {
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setUpdateBusy(false);
    }
  }

  async function installVersion(version: string) {
    setInstallingVersion(version);
    setPendingVersion(null);
    try {
      await api.installAppVersion(version);
      toast.success(t("settings.versionDone", { version }));
      try {
        await relaunch();
      } catch {
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setInstallingVersion(null);
    }
  }

  async function downloadJava(major: number) {
    setDownloadingJava(major);
    try {
      await api.downloadJava(major);
      await javaList.refetch();
      await runtimeJava.refetch();
      toast.success(t("settings.javaDownloaded"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setDownloadingJava(null);
    }
  }

  async function deleteJava(major: number) {
    try {
      await api.deleteRuntimeJava(major);
      await runtimeJava.refetch();
      toast.success(t("settings.javaDeleted"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function verifyJava(major: number) {
    try {
      const info = await api.verifyRuntimeJava(major);
      await runtimeJava.refetch();
      if (info) toast.success(`Java ${info.major} (${info.vendor}) · ${info.version}`);
      else toast.error(t("settings.javaBroken"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function exportBackup() {
    if (!isTauri()) return;
    try {
      const destination = await saveDialog({
        defaultPath: `lunex-backup-${new Date()
          .toISOString()
          .slice(0, 10)}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (!destination) return;
      setBackupBusy(true);
      await api.exportLauncherBackup(destination);
      toast.success(t("settings.backupSaved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBackupBusy(false);
    }
  }

  async function importBackup() {
    if (!isTauri()) return;
    try {
      const picked = await open({
        multiple: false,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (typeof picked !== "string") return;
      setRestoreBusy(true);
      await api.importLauncherBackup(picked);
      toast.success(t("settings.backupRestored"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setRestoreBusy(false);
    }
  }

  const filteredSections = SETTINGS_SECTIONS.filter((section) => {
    const label = t(section.key).toLowerCase();
    return label.includes(settingsQuery.trim().toLowerCase());
  });

  return (
    <div className="mx-auto w-full max-w-[1240px] px-6 pb-10 pt-5">
      <PageHeader
        title={t("settings.title")}
        description={t("settings.subtitle")}
        actions={
          <Button loading={saving} onClick={() => void saveAll()}>
            <Save className="h-4 w-4" />
            {t("settings.save")}
          </Button>
        }
      />

      <div className="mt-4 grid gap-4 lg:grid-cols-[212px_minmax(0,1fr)]">
        <aside className="hidden lg:block">
          <div className="sticky top-4 space-y-3">
            <div className="relative">
              <Search className="pointer-events-none absolute left-3.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
              <Input
                value={settingsQuery}
                onChange={(event) => setSettingsQuery(event.target.value)}
                placeholder={t("settings.search")}
                className="pl-9"
              />
            </div>
            <nav className="space-y-1">
              {filteredSections.map((section) => (
                <button
                  key={section.id}
                  type="button"
                  onClick={() =>
                    document
                      .getElementById(`settings-${section.id}`)
                      ?.scrollIntoView({ behavior: "smooth", block: "start" })
                  }
                  className="block w-full truncate rounded-xl px-3 py-2 text-left text-[13px] font-semibold text-muted-foreground transition-colors hover:bg-surface-high hover:text-foreground"
                >
                  {t(section.key)}
                </button>
              ))}
              {filteredSections.length === 0 ? (
                <p className="px-3 py-2 text-xs text-muted-foreground">
                  {t("settings.searchEmpty")}
                </p>
              ) : null}
            </nav>
          </div>
        </aside>

        <div className="min-w-0 space-y-4">
      <Card id="settings-appearance">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Palette className="h-4 w-4 text-primary" />
            {t("settings.appearance")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
              <Label className="flex h-5 items-center gap-1.5">
                <Languages className="h-3.5 w-3.5 text-muted-foreground" />
                {t("settings.language")}
              </Label>
              <Select
                value={form.language}
                onValueChange={(value) => void commit({ language: value })}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {LANGUAGES.map((language) => (
                    <SelectItem key={language.value} value={language.value}>
                      {language.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-2">
              <Label className="flex h-5 items-center gap-1.5">
                <Sun className="h-3.5 w-3.5 text-muted-foreground" />
                {t("settings.theme")}
              </Label>
              <Segmented
                value={form.theme}
                onChange={(theme) => void commit({ theme })}
                size="sm"
                options={THEMES.map((theme) => ({
                  value: theme.value,
                  label: t(theme.key),
                  icon: theme.icon,
                }))}
              />
            </div>
          </div>

          <div className="space-y-2">
            <Label>{t("settings.accent")}</Label>
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              {ACCENTS.map((accent) => {
                const selected = form.accent === accent.value;
                return (
                  <button
                    key={accent.value}
                    type="button"
                    aria-pressed={selected}
                    onClick={() => void commit({ accent: accent.value })}
                    className={cn(
                      "flex items-center gap-2 rounded-2xl px-3 py-2.5 text-xs font-bold transition-colors",
                      selected
                        ? "bg-secondary text-secondary-foreground"
                        : "bg-surface-high text-muted-foreground hover:text-foreground",
                    )}
                  >
                    <span
                      className={cn("h-3.5 w-3.5 shrink-0 rounded-full", accent.dot)}
                    />
                    <span className="truncate">{t(accent.key)}</span>
                    {selected ? (
                      <Check className="ml-auto h-3.5 w-3.5 shrink-0 text-primary" />
                    ) : null}
                  </button>
                );
              })}

              <Popover>
                <PopoverTrigger asChild>
                  <button
                    type="button"
                    aria-pressed={form.accent === "custom"}
                    className={cn(
                      "flex items-center gap-2 rounded-2xl px-3 py-2.5 text-xs font-bold transition-colors",
                      form.accent === "custom"
                        ? "bg-secondary text-secondary-foreground"
                        : "bg-surface-high text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {form.accent === "custom" && form.customAccent ? (
                      <span
                        className="h-3.5 w-3.5 shrink-0 rounded-full border border-outline-variant/40"
                        style={{ backgroundColor: form.customAccent }}
                      />
                    ) : (
                      <Palette className="h-3.5 w-3.5 shrink-0" />
                    )}
                    <span className="truncate">{t("settings.accent.custom")}</span>
                    {form.accent === "custom" ? (
                      <Check className="ml-auto h-3.5 w-3.5 shrink-0 text-primary" />
                    ) : null}
                  </button>
                </PopoverTrigger>
                <PopoverContent align="start" className="w-[268px]">
                  <p className="px-1 pb-2 text-[11px] font-extrabold uppercase tracking-wide text-muted-foreground">
                    {t("settings.accent.palette")}
                  </p>
                  <div className="grid grid-cols-6 gap-1.5">
                    {PALETTE_COLORS.map((color) => {
                      const selected =
                        form.accent === "custom" &&
                        form.customAccent?.toLowerCase() === color;
                      return (
                        <button
                          key={color}
                          type="button"
                          title={color}
                          aria-label={color}
                          onClick={() =>
                            void commit({ accent: "custom", customAccent: color })
                          }
                          className="flex h-9 w-9 items-center justify-center rounded-full ring-1 ring-outline-variant/40 transition-transform hover:scale-110 active:scale-95"
                          style={{ backgroundColor: color }}
                        >
                          {selected ? (
                            <Check className="h-4 w-4 text-white drop-shadow" />
                          ) : null}
                        </button>
                      );
                    })}
                  </div>
                  <label className="mt-3 flex cursor-pointer items-center gap-2.5 rounded-full bg-surface-high p-1.5 pr-3 transition-colors hover:bg-surface-highest">
                    <input
                      type="color"
                      value={form.customAccent || "#16a34a"}
                      onChange={(event) =>
                        void commit({
                          accent: "custom",
                          customAccent: event.target.value,
                        })
                      }
                      title={t("settings.accent.other")}
                      aria-label={t("settings.accent.other")}
                      className="h-7 w-7 shrink-0 cursor-pointer appearance-none rounded-full border-0 bg-transparent p-0 [&::-webkit-color-swatch-wrapper]:p-0 [&::-webkit-color-swatch]:rounded-full [&::-webkit-color-swatch]:border-0"
                    />
                    <span className="text-xs font-bold">
                      {t("settings.accent.other")}
                    </span>
                    <span className="ml-auto font-mono text-[11px] text-muted-foreground">
                      {(form.customAccent || "").toUpperCase() || "#—"}
                    </span>
                  </label>
                </PopoverContent>
              </Popover>
            </div>
          </div>

          <div className="space-y-4 border-t border-outline-variant/60 pt-4">
            <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
              <SlidersHorizontal className="h-3.5 w-3.5" />
              {t("settings.interface")}
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
              <div className="space-y-2">
                <Label>{t("settings.uiScale")}</Label>
                <Segmented
                  value={form.uiScale}
                  options={UI_SCALES.map((scale) => ({
                    value: scale.value,
                    label: t(scale.key),
                  }))}
                  onChange={(value) => void commit({ uiScale: value })}
                />
              </div>
              <div className="space-y-2">
                <Label>{t("settings.startPage")}</Label>
                <Segmented
                  value={form.startPage}
                  options={START_PAGES.map((page) => ({
                    value: page.value,
                    label: t(page.key),
                  }))}
                  onChange={(value) => void commit({ startPage: value })}
                />
              </div>
            </div>
            <ToggleRow
              label={t("settings.reduceMotion")}
              description={t("settings.reduceMotionHint")}
              checked={form.reduceMotion}
              onChange={(checked) => void commit({ reduceMotion: checked })}
            />
          </div>
        </CardContent>
      </Card>

      <Card id="settings-behavior">
        <CardHeader>
          <CardTitle>{t("settings.behavior")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <ToggleRow
            label={t("settings.closeOnLaunch")}
            checked={form.closeOnLaunch}
            onChange={(checked) => void commit({ closeOnLaunch: checked })}
          />
          <ToggleRow
            label={t("settings.minimizeOnLaunch")}
            checked={form.minimizeOnLaunch}
            onChange={(checked) => void commit({ minimizeOnLaunch: checked })}
          />
          <ToggleRow
            label={t("settings.openOnGameExit")}
            description={t("settings.openOnGameExitHint")}
            checked={form.openOnGameExit}
            onChange={(checked) => void commit({ openOnGameExit: checked })}
          />
          <ToggleRow
            label={t("settings.autoUpdate")}
            checked={form.autoUpdateLauncher}
            onChange={(checked) => void commit({ autoUpdateLauncher: checked })}
          />
          <div className="space-y-2">
            <Label>{t("settings.updateChannel")}</Label>
            <Segmented
              value={form.updateChannel ?? "stable"}
              options={UPDATE_CHANNELS.map((channel) => ({
                value: channel.value,
                label: t(channel.key),
              }))}
              onChange={(value) => void commit({ updateChannel: value })}
            />
            <p className="text-[11px] text-muted-foreground">
              {t("settings.updateChannelHint")}
            </p>
          </div>
          <ToggleRow
            label={t("settings.discordRpc")}
            checked={form.discordRpc}
            onChange={(checked) => void commit({ discordRpc: checked })}
          />
          <ToggleRow
            label={t("settings.lunexSkins")}
            description={t("settings.lunexSkinsHint")}
            checked={form.lunexSkins}
            onChange={(checked) => void commit({ lunexSkins: checked })}
          />
        </CardContent>
      </Card>

      <Card id="settings-media">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Music2 className="h-4 w-4 text-primary" />
            {t("settings.media")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <ToggleRow
            label={t("settings.musicIntegration")}
            description={t("settings.musicHint")}
            checked={form.musicIntegration}
            onChange={(checked) => void commit({ musicIntegration: checked })}
          />
          <div className="space-y-2">
            <Label>{t("settings.musicPosition")}</Label>
            <Segmented
              value={form.musicWidgetPosition}
              options={MEDIA_POSITIONS.map((position) => ({
                value: position.value,
                label: t(position.key),
              }))}
              onChange={(value) => void commit({ musicWidgetPosition: value })}
            />
          </div>
        </CardContent>
      </Card>

      <Card id="settings-data">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <HardDrive className="h-4 w-4 text-primary" />
            {t("settings.data")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="space-y-1">
            <Label>{t("settings.dataFolder")}</Label>
            <p className="break-all rounded-2xl bg-surface-high p-2.5 font-mono text-[11px]">
              {form.dataDir || system?.dataDir || "—"}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" onClick={() => void changeDataDir()}>
              <FolderOpen className="h-3.5 w-3.5" />
              {t("settings.changeFolder")}
            </Button>
            {system?.dataDir ? (
              <Button
                variant="ghost"
                size="sm"
                onClick={() =>
                  void api
                    .openPath(system.dataDir)
                    .catch((error) => toastError(t, error))
                }
              >
                <ExternalLink className="h-3.5 w-3.5" />
                {t("settings.openDataFolder")}
              </Button>
            ) : null}
          </div>
          <ToggleRow
            label={t("settings.moveData")}
            description={t("settings.moveDataHint")}
            checked={moveData}
            onChange={setMoveData}
          />
        </CardContent>
      </Card>

      <Card id="settings-memory">
        <CardHeader>
          <CardTitle>{t("settings.memory")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("settings.defaultRam")}</Label>
              <span className="text-muted-foreground">{form.memoryMaxMb} MB</span>
            </div>
            <Slider
              value={[form.memoryMaxMb]}
              min={1024}
              max={maxAllowed}
              step={512}
              onValueChange={(value) => {
                const next = clamp(value[0] ?? 4096, 1024, maxAllowed);
                patchLocal({
                  memoryMaxMb: next,
                  memoryMinMb: Math.min(form.memoryMinMb, next),
                });
              }}
            />
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("settings.minRam")}</Label>
              <span className="text-muted-foreground">{form.memoryMinMb} MB</span>
            </div>
            <Slider
              value={[form.memoryMinMb]}
              min={512}
              max={Math.min(form.memoryMaxMb, maxAllowed)}
              step={256}
              onValueChange={(value) =>
                patchLocal({ memoryMinMb: value[0] ?? 512 })
              }
            />
          </div>
        </CardContent>
      </Card>

      <Card id="settings-java">
        <CardHeader>
          <CardTitle>{t("settings.java")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="global-jvm">{t("settings.jvmArgs")}</Label>
              <Textarea
                id="global-jvm"
                value={form.jvmArgs}
                onChange={(event) => patchLocal({ jvmArgs: event.target.value })}
                className="min-h-[64px] font-mono text-xs"
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="global-game">{t("settings.gameArgs")}</Label>
              <Textarea
                id="global-game"
                value={form.gameArgs}
                onChange={(event) => patchLocal({ gameArgs: event.target.value })}
                className="min-h-[64px] font-mono text-xs"
              />
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <Label>{t("settings.javaList")}</Label>
              <div className="flex gap-1.5">
                {[8, 17, 21].map((major) => (
                  <Button
                    key={major}
                    variant="outline"
                    size="sm"
                    loading={downloadingJava === major}
                    onClick={() => void downloadJava(major)}
                  >
                    <Download className="h-3 w-3" />
                    Java {major}
                  </Button>
                ))}
              </div>
            </div>
            {javaList.isPending ? (
              <p className="text-xs text-muted-foreground">{t("common.loading")}</p>
            ) : (javaList.data?.length ?? 0) === 0 ? (
              <p className="text-xs text-muted-foreground">{t("settings.noJava")}</p>
            ) : (
              <div className="space-y-1">
                {javaList.data!.map((java) => (
                  <div
                    key={java.path}
                    className="flex flex-wrap items-center gap-2 rounded-2xl bg-surface-low p-2.5 text-xs"
                  >
                    <Badge variant="secondary">Java {java.major}</Badge>
                    <span className="font-mono text-[11px] text-muted-foreground">
                      {java.version}
                    </span>
                    <span className="text-[11px] text-muted-foreground">
                      {java.vendor} · {java.arch}
                    </span>
                    <span className="ml-auto max-w-full truncate font-mono text-[10px] text-muted-foreground">
                      {java.path}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <Label>{t("settings.javaManaged")}</Label>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => void runtimeJava.refetch()}
              >
                <RefreshCw className="h-3.5 w-3.5" />
                {t("common.refresh")}
              </Button>
            </div>
            {runtimeJava.isPending ? (
              <p className="text-xs text-muted-foreground">{t("common.loading")}</p>
            ) : (runtimeJava.data?.length ?? 0) === 0 ? (
              <p className="text-xs text-muted-foreground">
                {t("settings.javaManagedEmpty")}
              </p>
            ) : (
              <div className="space-y-1">
                {runtimeJava.data!.map((java) => (
                  <div
                    key={java.major}
                    className="flex flex-wrap items-center gap-2 rounded-2xl bg-surface-low p-2.5 text-xs"
                  >
                    <Badge variant="secondary">Java {java.major}</Badge>
                    <span className="text-[11px] text-muted-foreground">
                      {formatBytes(java.bytes)}
                    </span>
                    {java.valid ? (
                      <span className="text-[11px] text-muted-foreground">
                        {java.version} · {java.vendor}
                      </span>
                    ) : (
                      <span className="text-[11px] font-semibold text-destructive">
                        {t("settings.javaBroken")}
                      </span>
                    )}
                    <div className="ml-auto flex gap-1.5">
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => void verifyJava(java.major)}
                      >
                        <ShieldCheck className="h-3 w-3" />
                        {t("settings.javaVerify")}
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        onClick={() => void deleteJava(java.major)}
                        title={t("settings.javaDelete")}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </CardContent>
      </Card>

      <Card id="settings-downloads">
        <CardHeader>
          <CardTitle>{t("settings.downloads")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid gap-3 sm:grid-cols-3">
          <div className="space-y-2">
            <Label htmlFor="threads">{t("settings.threads")}</Label>
            <Input
              id="threads"
              type="number"
              min={1}
              max={32}
              value={form.downloadThreads}
              onChange={(event) =>
                patchLocal({
                  downloadThreads: clamp(Number(event.target.value) || 1, 1, 32),
                })
              }
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="speed">{t("settings.speedLimit")}</Label>
            <Input
              id="speed"
              type="number"
              min={0}
              value={form.speedLimitKbps}
              onChange={(event) =>
                patchLocal({ speedLimitKbps: Math.max(0, Number(event.target.value) || 0) })
              }
            />
            <p className="text-[11px] text-muted-foreground">
              {t("settings.speedLimitHint")}
            </p>
          </div>
          <div className="space-y-2">
            <Label htmlFor="proxy">{t("settings.proxy")}</Label>
            <Input
              id="proxy"
              value={form.proxy}
              onChange={(event) => patchLocal({ proxy: event.target.value })}
              placeholder="http://127.0.0.1:8080"
              className="font-mono text-xs"
            />
            <p className="text-[11px] text-muted-foreground">{t("settings.proxyHint")}</p>
          </div>
          </div>
          <ToggleRow
            label={t("settings.autoInstallDeps")}
            description={t("settings.autoInstallDepsHint")}
            checked={form.autoInstallDependencies}
            onChange={(checked) => void commit({ autoInstallDependencies: checked })}
          />
        </CardContent>
      </Card>

      <Card id="settings-api">
        <CardHeader>
          <CardTitle>{t("settings.api")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="space-y-2">
            <Label htmlFor="ms-client">{t("settings.microsoftClientId")}</Label>
            <Input
              id="ms-client"
              value={form.microsoftClientId}
              onChange={(event) => patchLocal({ microsoftClientId: event.target.value })}
              className="font-mono text-xs"
            />
            <p className="text-[11px] text-muted-foreground">
              {t("settings.microsoftHint")}
            </p>
          </div>
          <div className="space-y-2">
            <Label htmlFor="cf-key">{t("settings.curseforgeKey")}</Label>
            <Input
              id="cf-key"
              value={form.curseforgeApiKey}
              onChange={(event) => patchLocal({ curseforgeApiKey: event.target.value })}
              className="font-mono text-xs"
            />
            <p className="text-[11px] text-muted-foreground">
              {t("settings.curseforgeHint")}
            </p>
          </div>
          <div className="space-y-2">
            <Label htmlFor="modrinth-agent">{t("settings.modrinthAgent")}</Label>
            <Input
              id="modrinth-agent"
              value={form.modrinthUserAgent}
              onChange={(event) => patchLocal({ modrinthUserAgent: event.target.value })}
              className="font-mono text-xs"
            />
          </div>
        </CardContent>
      </Card>

      <Card id="settings-maintenance">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Wrench className="h-4 w-4 text-primary" />
            {t("settings.maintenance")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" size="sm" onClick={() => void clearCache()}>
              <Trash2 className="h-3.5 w-3.5" />
              {t("settings.clearCache")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              loading={integrityBusy}
              onClick={() => void checkIntegrity()}
            >
              <ShieldCheck className="h-3.5 w-3.5" />
              {t("settings.checkIntegrity")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              loading={diagnosticsBusy}
              onClick={() => void exportDiagnostics()}
            >
              <Download className="h-3.5 w-3.5" />
              {t("settings.exportDiagnostics")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              loading={backupBusy}
              onClick={() => void exportBackup()}
            >
              <HardDrive className="h-3.5 w-3.5" />
              {t("settings.backupExport")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              loading={restoreBusy}
              onClick={() => void importBackup()}
            >
              <FolderOpen className="h-3.5 w-3.5" />
              {t("settings.backupImport")}
            </Button>
          </div>
          <p className="text-[11px] text-muted-foreground">
            {t("settings.backupHint")}
          </p>

          {integrity ? (
            <div className="rounded-2xl bg-surface-low p-3 text-xs">
              <p>
                {t("settings.integrityResult")}: {integrity.checked}
              </p>
              {integrity.broken.length === 0 ? (
                <p className="mt-1 flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  {t("settings.noBroken")}
                </p>
              ) : (
                <div className="mt-1">
                  <p className="font-medium text-destructive">
                    {t("settings.brokenFiles")}: {integrity.broken.length}
                  </p>
                  <div className="mt-1 max-h-32 overflow-auto font-mono text-[10px] text-muted-foreground scrollbar-thin">
                    {integrity.broken.map((file) => (
                      <p key={file} className="truncate">
                        {file}
                      </p>
                    ))}
                  </div>
                </div>
              )}
            </div>
          ) : null}

          <div className="rounded-2xl bg-surface-low p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p className="text-sm font-medium">{t("settings.updateApp")}</p>
                <p className="text-[11px] text-muted-foreground">
                  {updateInfo
                    ? updateInfo.available
                      ? `${t("settings.updateAvailable")}: ${updateInfo.version}`
                      : updateInfo.error
                        ? t("settings.updateError")
                        : t("settings.upToDate")
                    : t("settings.updateError")}
                </p>
              </div>
              <div className="flex gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  loading={updateBusy}
                  onClick={() => void checkUpdate()}
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  {t("common.refresh")}
                </Button>
                {updateInfo?.available ? (
                  <Button size="sm" loading={updateBusy} onClick={() => void installUpdate()}>
                    {t("settings.installUpdate")}
                  </Button>
                ) : null}
              </div>
            </div>
            {updateInfo?.notes ? (
              <p className="mt-2 whitespace-pre-wrap break-words text-[11px] text-muted-foreground">
                {updateInfo.notes.slice(0, 1200)}
              </p>
            ) : null}
          </div>

          <div className="rounded-2xl bg-surface-low p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p className="text-sm font-medium">{t("settings.versions")}</p>
                <p className="max-w-[52ch] text-[11px] text-muted-foreground">
                  {t("settings.versionsHint")}
                </p>
              </div>
              <Button
                variant="outline"
                size="sm"
                onClick={() => setVersionsOpen((value) => !value)}
              >
                <RefreshCw className="h-3.5 w-3.5" />
                {versionsOpen ? t("settings.versionsHide") : t("settings.versionsShow")}
              </Button>
            </div>
            {versionsOpen ? (
              releases.isPending ? (
                <p className="mt-3 flex items-center gap-2 text-[11px] text-muted-foreground">
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  {t("common.loading")}
                </p>
              ) : releases.isError ? (
                <p className="mt-3 text-[11px] text-muted-foreground">
                  {t("settings.versionsError")}
                </p>
              ) : (releases.data ?? []).length === 0 ? (
                <p className="mt-3 text-[11px] text-muted-foreground">
                  {t("settings.versionsEmpty")}
                </p>
              ) : (
                <div className="mt-3 max-h-72 space-y-1 overflow-auto pr-1 scrollbar-thin">
                  {(releases.data ?? []).map((release) => {
                    const current = release.version === system?.version;
                    return (
                      <div
                        key={release.tag}
                        className="flex items-center gap-2 rounded-xl bg-card px-3 py-2"
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-1.5">
                            <span className="text-sm font-semibold">
                              v{release.version}
                            </span>
                            {current ? (
                              <Badge variant="success" className="px-2 py-0 text-[10px]">
                                {t("settings.versionCurrent")}
                              </Badge>
                            ) : null}
                            {release.prerelease ? (
                              <Badge variant="secondary" className="px-2 py-0 text-[10px]">
                                {t("settings.versionBeta")}
                              </Badge>
                            ) : null}
                          </div>
                          {releaseDate(release) ? (
                            <p className="text-[11px] text-muted-foreground">
                              {releaseDate(release)}
                            </p>
                          ) : null}
                        </div>
                        <Button
                          size="sm"
                          variant={current ? "ghost" : "outline"}
                          disabled={current || installingVersion !== null}
                          loading={installingVersion === release.version}
                          onClick={() => setPendingVersion(release.version)}
                        >
                          {current
                            ? t("settings.versionInstalledLabel")
                            : t("settings.versionInstall")}
                        </Button>
                      </div>
                    );
                  })}
                </div>
              )
            ) : null}
          </div>
        </CardContent>
      </Card>

      <Card id="settings-about">
        <CardHeader>
          <CardTitle>{t("settings.about")}</CardTitle>
        </CardHeader>
        <CardContent className="grid gap-3 sm:grid-cols-2">
          <Info label={t("settings.version")} value={`v${system?.version ?? "1.6.0"}`} />
          <Info label={t("settings.os")} value={system?.os ?? "—"} />
          <Info label={t("settings.arch")} value={system?.arch ?? "—"} />
          <Info
            label={t("settings.totalMemory")}
            value={formatBytes((system?.totalMemoryMb ?? 0) * 1024 * 1024)}
          />
          <Info
            label={t("settings.dataDir")}
            value={form.dataDir || system?.dataDir || "—"}
            mono
            className="sm:col-span-2"
          />
          <Info
            label={t("settings.keyring")}
            value={
              keyring.isPending
                ? t("common.loading")
                : keyring.data
                  ? t("settings.available")
                  : t("settings.unavailable")
            }
          />
          <Info label={t("settings.diagnostics")} value="Tauri 2 · Rust" />
        </CardContent>
      </Card>

      <div className="flex justify-end pb-4">
        <Button loading={saving} onClick={() => void saveAll()}>
          <Save className="h-4 w-4" />
          {t("settings.save")}
        </Button>
      </div>
        </div>
      </div>

      {saving ? (
        <p className="fixed bottom-4 left-1/2 flex -translate-x-1/2 items-center gap-2 rounded-full border bg-card px-3 py-1.5 text-xs text-muted-foreground shadow-lg">
          <Loader2 className="h-3.5 w-3.5 animate-spin text-primary" />
          {t("common.loading")}
        </p>
      ) : null}

      <ConfirmDialog
        open={pendingVersion !== null}
        onOpenChange={(open) => {
          if (!open) setPendingVersion(null);
        }}
        title={t("settings.versionConfirmTitle")}
        description={t("settings.versionConfirmDesc", {
          version: shownPendingVersion ?? "",
        })}
        confirmLabel={t("settings.versionInstall")}
        cancelLabel={t("common.cancel")}
        loading={installingVersion !== null}
        onConfirm={() => {
          if (pendingVersion) void installVersion(pendingVersion);
        }}
      />
    </div>
  );
}

function ToggleRow({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-2xl bg-surface-low p-3.5">
      <div className="min-w-0">
        <p className="text-sm">{label}</p>
        {description ? (
          <p className="text-[11px] text-muted-foreground">{description}</p>
        ) : null}
      </div>
      <Switch checked={checked} onCheckedChange={onChange} />
    </div>
  );
}

function Info({
  label,
  value,
  mono,
  className,
}: {
  label: string;
  value: string;
  mono?: boolean;
  className?: string;
}) {
  return (
    <div className={className}>
      <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
        {label}
      </p>
      <p className={`mt-0.5 break-all text-sm ${mono ? "font-mono text-[11px]" : ""}`}>
        {value}
      </p>
    </div>
  );
}

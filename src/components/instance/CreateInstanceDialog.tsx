import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { ImagePlus, Loader2, Wand2 } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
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
import { api, isTauri } from "@/lib/api";
import { errorText, toastError } from "@/lib/errors";
import { clamp } from "@/lib/utils";
import { useImageSrc } from "@/lib/useImage";
import { useAppStore } from "@/stores/app";
import { formatBytes } from "@/lib/format";

interface CreateInstanceDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const LOADERS = ["vanilla", "fabric", "quilt", "forge", "neoforge"] as const;

export function CreateInstanceDialog({ open, onOpenChange }: CreateInstanceDialogProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const settings = useAppStore((state) => state.settings);
  const system = useAppStore((state) => state.system);
  const groups = useAppStore((state) => state.groups);
  const patchInstance = useAppStore((state) => state.patchInstance);
  const setSelected = useAppStore((state) => state.setSelectedInstance);
  const refreshInstances = useAppStore((state) => state.refreshInstances);

  const maxMemory = Math.max(2048, Math.floor((system?.totalMemoryMb ?? 8192) / 512) * 512);
  const [name, setName] = useState("");
  const [gameVersion, setGameVersion] = useState("");
  const [loaderKind, setLoaderKind] = useState<string>("vanilla");
  const [loaderVersion, setLoaderVersion] = useState("");
  const [group, setGroup] = useState("");
  const [iconPath, setIconPath] = useState<string | null>(null);
  const [memory, setMemory] = useState(
    clamp(settings?.memoryMaxMb ?? 4096, 1024, maxMemory),
  );
  const [busy, setBusy] = useState(false);
  const [recommending, setRecommending] = useState(false);

  const iconPreview = useImageSrc(iconPath);

  const manifest = useQuery({
    queryKey: ["version-manifest"],
    queryFn: api.getVersionManifest,
    staleTime: 10 * 60_000,
  });

  const versions = useMemo(() => {
    const list = manifest.data?.versions ?? [];
    return list.filter((version) => {
      if (version.type === "release") return true;
      if (version.type === "snapshot") return !!settings?.showSnapshots;
      return !!settings?.showOldVersions;
    });
  }, [manifest.data, settings?.showSnapshots, settings?.showOldVersions]);

  const loaderVersions = useQuery({
    queryKey: ["loader-versions", loaderKind, gameVersion],
    queryFn: () => api.getLoaderVersions(loaderKind, gameVersion),
    enabled: loaderKind !== "vanilla" && !!gameVersion,
    staleTime: 5 * 60_000,
  });

  useEffect(() => {
    if (!open) return;
    setName("");
    setGameVersion("");
    setLoaderKind("vanilla");
    setLoaderVersion("");
    setGroup("");
    setIconPath(null);
    setMemory(clamp(settings?.memoryMaxMb ?? 4096, 1024, maxMemory));
  }, [open, settings?.memoryMaxMb, maxMemory]);

  useEffect(() => {
    if (loaderKind === "vanilla") {
      setLoaderVersion("");
      return;
    }
    const list = loaderVersions.data;
    if (!list) return;
    setLoaderVersion((current) =>
      list.some((item) => item.version === current)
        ? current
        : (list.find((item) => item.stable)?.version ?? list[0]?.version ?? ""),
    );
  }, [loaderKind, loaderVersions.data]);

  async function chooseIcon() {
    if (!isTauri()) return;
    try {
      const picked = await openDialog({
        multiple: false,
        directory: false,
        filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
      });
      if (typeof picked === "string") setIconPath(picked);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function recommend() {
    setRecommending(true);
    try {
      const value = await api.recommendMemory();
      setMemory(clamp(Math.round(value / 512) * 512, 1024, maxMemory));
    } catch (error) {
      toastError(t, error);
    } finally {
      setRecommending(false);
    }
  }

  async function submit() {
    if (busy) return;
    if (!name.trim() || !gameVersion) return;
    if (loaderKind !== "vanilla" && !loaderVersion) return;
    setBusy(true);
    const toastId = toast.loading(
      t("instances.creatingToast", { name: name.trim() }),
      { description: t("instances.creatingToastDesc") },
    );
    onOpenChange(false);
    try {
      const instance = await api.createInstance({
        name: name.trim(),
        gameVersion,
        loaderKind,
        loaderVersion: loaderKind === "vanilla" ? "" : loaderVersion,
        group: group.trim() || null,
        iconPath,
        memoryMaxMb: memory,
      });
      patchInstance(instance);
      setSelected(instance.id);
      await refreshInstances();
      toast.success(t("instances.created"), { id: toastId });
      navigate(`/instances/${instance.id}`);
    } catch (error) {
      toast.error(errorText(t, error), { id: toastId });
    } finally {
      setBusy(false);
    }
  }

  const loaderReady = loaderKind === "vanilla" || !!loaderVersion;
  const canCreate =
    !!name.trim() && !!gameVersion && loaderReady && !busy && !loaderVersions.isFetching;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90vh] max-w-xl overflow-y-auto scrollbar-thin">
        <DialogHeader>
          <DialogTitle>{t("instances.createTitle")}</DialogTitle>
          <DialogDescription>{t("instances.createDesc")}</DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="flex items-center gap-3">
            <div className="flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-xl border border-dashed border-border bg-muted/40">
              {iconPreview ? (
                <img src={iconPreview} alt="" className="h-full w-full object-cover" />
              ) : (
                <ImagePlus className="h-5 w-5 text-muted-foreground" />
              )}
            </div>
            <div className="min-w-0 flex-1">
              <Label>{t("instances.iconLabel")}</Label>
              <div className="mt-1 flex gap-2">
                <Button type="button" variant="outline" size="sm" onClick={() => void chooseIcon()}>
                  {t("instances.chooseIcon")}
                </Button>
                {iconPath ? (
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() => setIconPath(null)}
                  >
                    {t("common.reset")}
                  </Button>
                ) : null}
              </div>
            </div>
          </div>

          <div className="space-y-2">
            <Label htmlFor="instance-name">{t("instances.nameLabel")}</Label>
            <Input
              id="instance-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder={t("instances.namePlaceholder")}
              maxLength={64}
            />
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label>{t("instances.versionLabel")}</Label>
              <Select
                value={gameVersion}
                onValueChange={(value) => {
                  setGameVersion(value);
                  setLoaderVersion("");
                }}
              >
                <SelectTrigger>
                  <SelectValue placeholder={t("instances.versionPlaceholder")} />
                </SelectTrigger>
                <SelectContent>
                  {manifest.isPending ? (
                    <div className="flex items-center gap-2 px-2 py-3 text-xs text-muted-foreground">
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      {t("common.loading")}
                    </div>
                  ) : (
                    versions.map((version) => (
                      <SelectItem key={version.id} value={version.id}>
                        {version.id}
                        {version.type !== "release" ? ` · ${version.type}` : ""}
                      </SelectItem>
                    ))
                  )}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-2">
              <Label>{t("instances.loaderLabel")}</Label>
              <Select
                value={loaderKind}
                onValueChange={(value) => {
                  setLoaderKind(value);
                  setLoaderVersion("");
                }}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {LOADERS.map((loader) => (
                    <SelectItem key={loader} value={loader}>
                      {loader === "vanilla" ? "Vanilla" : loader === "neoforge" ? "NeoForge" : loader[0].toUpperCase() + loader.slice(1)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>

          {loaderKind !== "vanilla" ? (
            <div className="space-y-2">
              <Label>{t("instances.loaderVersionLabel")}</Label>
              <Select
                value={loaderVersion}
                onValueChange={setLoaderVersion}
                disabled={!gameVersion || loaderVersions.isFetching}
              >
                <SelectTrigger>
                  <SelectValue
                    placeholder={
                      !gameVersion
                        ? t("instances.versionPlaceholder")
                        : loaderVersions.isFetching
                          ? t("common.loading")
                          : t("instances.loaderVersionPlaceholder")
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {(loaderVersions.data ?? []).map((version) => (
                    <SelectItem key={version.version} value={version.version}>
                      {version.version}
                      {version.stable ? "" : " · beta"}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {gameVersion && !loaderVersions.isFetching && (loaderVersions.data?.length ?? 0) === 0 ? (
                <p className="text-xs text-destructive">{t("common.noResults")}</p>
              ) : null}
            </div>
          ) : null}

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="instance-group">{t("instances.group")}</Label>
              <Input
                id="instance-group"
                value={group}
                onChange={(event) => setGroup(event.target.value)}
                placeholder={t("instances.groupPlaceholder")}
                list="instance-groups"
              />
              <datalist id="instance-groups">
                {groups.map((item) => (
                  <option key={item} value={item} />
                ))}
              </datalist>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <Label>
                  {t("instances.memoryLabel")}: {memory} MB
                </Label>
                <Button
                  variant="ghost"
                  size="sm"
                  className="h-7 gap-1.5 px-2 text-[11px]"
                  loading={recommending}
                  onClick={() => void recommend()}
                >
                  <Wand2 className="h-3 w-3" />
                  {t("instances.memoryRecommend")}
                </Button>
              </div>
              <Slider
                value={[memory]}
                min={1024}
                max={maxMemory}
                step={512}
                onValueChange={(value) => setMemory(value[0] ?? 4096)}
                className="pt-3"
              />
              <p className="text-[11px] text-muted-foreground">
                {formatBytes(memory * 1024 * 1024)} / {formatBytes((system?.totalMemoryMb ?? 0) * 1024 * 1024)}
              </p>
            </div>
          </div>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)} disabled={busy}>
            {t("common.cancel")}
          </Button>
          <Button loading={busy} disabled={!canCreate} onClick={() => void submit()}>
            {busy ? t("instances.creating") : t("instances.createButton")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { IdleAnimation, SkinViewer } from "skinview3d";
import {
  AlertCircle,
  Check,
  Download,
  History,
  ImagePlus,
  KeyRound,
  Save,
  Search,
  Trash2,
  UserRoundSearch,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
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
import { api, isTauri } from "@/lib/api";
import { errorText, toastError } from "@/lib/errors";
import { clearImageCache } from "@/lib/useImage";
import { offlineSkinPath } from "@/components/common/AccountAvatar";
import { useAppStore } from "@/stores/app";
import { cn } from "@/lib/utils";
import type { AccountRecord, GallerySkin, SkinLookup } from "@/types";

interface Props {
  account: AccountRecord | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

interface SkinPreset {
  id: string;
  name: string;
  skinDataUrl: string;
  model: string;
  cape: string | null;
  at: number;
}

function presetKey(accountId: string) {
  return `lunex.skin.presets.${accountId}`;
}

function readPresets(accountId: string): SkinPreset[] {
  try {
    const raw = localStorage.getItem(presetKey(accountId));
    const parsed = raw ? (JSON.parse(raw) as unknown) : null;
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(
      (item): item is SkinPreset =>
        !!item &&
        typeof item === "object" &&
        typeof (item as SkinPreset).id === "string" &&
        typeof (item as SkinPreset).skinDataUrl === "string",
    );
  } catch {
    return [];
  }
}

function writePresets(accountId: string, presets: SkinPreset[]) {
  try {
    localStorage.setItem(presetKey(accountId), JSON.stringify(presets.slice(0, 24)));
  } catch {
  }
}

async function toDataUrl(source: string): Promise<string> {
  if (source.startsWith("data:")) return source;
  const response = await fetch(source);
  const blob = await response.blob();
  return await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

function toastApplied(
  applied: { instanceName: string; ok: boolean; cslInstalled: boolean; message: string | null }[],
  t: (key: string, options?: Record<string, unknown>) => string,
) {
  const okCount = applied.filter((item) => item.ok).length;
  if (applied.length > 0) {
    toast.success(t("accounts.skinApplySummary", { ok: okCount, total: applied.length }));
  }
  for (const item of applied) {
    if (!item.ok && item.message) {
      toast.error(`${item.instanceName}: ${item.message}`);
    } else if (item.cslInstalled) {
      toast.message(`${item.instanceName}: ${t("accounts.cslAutoInstall")}`);
    }
  }
}

export function SkinEditor({ account, open, onOpenChange }: Props) {
  const { t } = useTranslation();
  const lunexSkins = useAppStore((state) => state.settings?.lunexSkins ?? true);
  const queryClient = useQueryClient();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [previewModel, setPreviewModel] = useState("classic");
  const [busy, setBusy] = useState(false);
  const [viewerError, setViewerError] = useState<string | null>(null);
  const [lookupName, setLookupName] = useState("");
  const [lookupBusy, setLookupBusy] = useState(false);
  const [lookup, setLookup] = useState<SkinLookup | null>(null);
  const [presets, setPresets] = useState<SkinPreset[]>([]);
  const [presetName, setPresetName] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [gallery, setGallery] = useState<GallerySkin[]>([]);
  const [galleryCursor, setGalleryCursor] = useState<string | null>(null);
  const [galleryBusy, setGalleryBusy] = useState(false);
  const [galleryError, setGalleryError] = useState(false);

  const skin = useQuery({
    queryKey: ["skin", account?.id],
    queryFn: () => api.getSkinData(account!.id),
    enabled: open && !!account,
  });

  const previewSkin = lookup?.skinDataUrl ?? skin.data?.skinUrl ?? null;
  const isMicrosoft = account?.kind === "microsoft";

  useEffect(() => {
    if (!account) return;
    setLookupName(account.username);
    setLookup(null);
    setPresets(readPresets(account.id));
    setPresetName("");
  }, [account, open]);

  useEffect(() => {
    if (!skin.data) return;
    setPreviewModel(skin.data.skinModel === "slim" ? "slim" : "classic");
  }, [skin.data]);

  useEffect(() => {
    if (!open || !canvasRef.current || !account) return;
    const canvas = canvasRef.current;
    let viewer: SkinViewer | null = null;
    setViewerError(null);
    try {
      viewer = new SkinViewer({
        canvas,
        width: 260,
        height: 320,
        model: previewModel === "slim" ? "slim" : "default",
      });
      viewer.autoRotate = true;
      viewer.autoRotateSpeed = 0.8;
      viewer.animation = new IdleAnimation();
      if (previewSkin) {
        viewer
          .loadSkin(previewSkin, {
            model: previewModel === "slim" ? "slim" : "default",
          })
          .catch(() => setViewerError(t("errors.generic")));
      }
    } catch {
      setViewerError(t("errors.generic"));
    }
    return () => {
      viewer?.dispose();
    };
  }, [open, account, previewModel, previewSkin, t]);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setGalleryBusy(true);
    setGalleryError(false);
    api
      .lunexGallery(null)
      .then((page) => {
        if (cancelled) return;
        setGallery(page.items);
        setGalleryCursor(page.nextCursor);
      })
      .catch(() => {
        if (!cancelled) {
          setGallery([]);
          setGalleryCursor(null);
          setGalleryError(true);
        }
      })
      .finally(() => {
        if (!cancelled) setGalleryBusy(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open]);

  async function findSkin() {
    if (!lookupName.trim()) return;
    setLookupBusy(true);
    try {
      const result = await api.lookupSkin(lookupName.trim());
      setLookup(result);
      if (result.found && result.model) {
        setPreviewModel(result.model === "slim" ? "slim" : "classic");
      }
      if (!result.found && result.message) {
        toast.warning(result.message);
      } else if (result.message) {
        toast.message(result.message);
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setLookupBusy(false);
    }
  }

  async function applyFoundSkin() {
    if (!account || !lookup?.skinDataUrl) return;
    setBusy(true);
    try {
      const result = await api.applySkinData(
        account.id,
        lookup.skinDataUrl,
        previewModel,
      );
      await skin.refetch();
      await queryClient.invalidateQueries({ queryKey: ["accounts"] });
      if (account) clearImageCache(offlineSkinPath(account));
      setLookup(null);
      toast.success(t("accounts.skinUpdated"));
      toastApplied(result.applied, t);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function uploadSkin() {
    if (!account || !isTauri()) return;
    try {
      const picked = await openDialog({
        multiple: false,
        directory: false,
        filters: [{ name: "Skin", extensions: ["png"] }],
      });
      if (typeof picked !== "string") return;
      setBusy(true);
      const result = await api.uploadSkin(account.id, picked, previewModel);
      await skin.refetch();
      await queryClient.invalidateQueries({ queryKey: ["accounts"] });
      if (account) clearImageCache(offlineSkinPath(account));
      toast.success(t("accounts.skinUpdated"));
      toastApplied(result.applied, t);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function applyGallery(item: GallerySkin) {
    if (!account) return;
    setBusy(true);
    try {
      const result = await api.applyGallerySkin(
        account.id,
        item.textureUrl,
        item.model,
      );
      await skin.refetch();
      await queryClient.invalidateQueries({ queryKey: ["accounts"] });
      clearImageCache(offlineSkinPath(account));
      setPreviewModel(item.model === "slim" ? "slim" : "classic");
      toast.success(t("accounts.skinUpdated"));
      toastApplied(result.applied, t);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function loadMoreGallery() {
    if (!galleryCursor || galleryBusy) return;
    setGalleryBusy(true);
    try {
      const page = await api.lunexGallery(galleryCursor);
      setGallery((current) => [...current, ...page.items]);
      setGalleryCursor(page.nextCursor);
    } catch (error) {
      toastError(t, error);
    } finally {
      setGalleryBusy(false);
    }
  }

  async function applyCape(capeId: string | null) {
    if (!account) return;
    setBusy(true);
    try {
      await api.setCape(account.id, capeId);
      await skin.refetch();
      if (account) clearImageCache(offlineSkinPath(account));
      toast.success(t("common.success"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function savePreset() {
    if (!account) return;
    const source = lookup?.skinDataUrl ?? skin.data?.skinUrl ?? null;
    if (!source) {
      toast.error(t("accounts.noSkin"));
      return;
    }
    setExportBusy(true);
    try {
      const dataUrl = await toDataUrl(source);
      const name =
        presetName.trim() || `${t("accounts.presetDefault")} ${presets.length + 1}`;
      const preset: SkinPreset = {
        id: crypto.randomUUID(),
        name,
        skinDataUrl: dataUrl,
        model: previewModel,
        cape: activeCape,
        at: Date.now(),
      };
      const next = [preset, ...presets];
      setPresets(next);
      writePresets(account.id, next);
      setPresetName("");
      toast.success(t("accounts.presetSaved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setExportBusy(false);
    }
  }

  async function applyPreset(preset: SkinPreset) {
    if (!account) return;
    setBusy(true);
    try {
      setPreviewModel(preset.model === "slim" ? "slim" : "classic");
      const result = await api.applySkinData(
        account.id,
        preset.skinDataUrl,
        preset.model,
      );
      await skin.refetch();
      await queryClient.invalidateQueries({ queryKey: ["accounts"] });
      if (account) clearImageCache(offlineSkinPath(account));
      toast.success(t("accounts.presetRestored"));
      toastApplied(result.applied, t);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  function removePreset(id: string) {
    if (!account) return;
    const next = presets.filter((preset) => preset.id !== id);
    setPresets(next);
    writePresets(account.id, next);
  }

  async function exportSkin(format: "png" | "json") {
    if (!account) return;
    const source = lookup?.skinDataUrl ?? skin.data?.skinUrl ?? null;
    if (!source) {
      toast.error(t("accounts.noSkin"));
      return;
    }
    if (!isTauri()) return;
    try {
      const destination = await saveDialog({
        defaultPath: `${account.username}-skin.${format}`,
        filters: [
          format === "png"
            ? { name: "PNG", extensions: ["png"] }
            : { name: "JSON", extensions: ["json"] },
        ],
      });
      if (!destination) return;
      setExportBusy(true);
      const dataUrl = await toDataUrl(source);
      if (format === "png") {
        await api.saveDataUrl(destination, dataUrl);
      } else {
        await api.saveTextFile(
          destination,
          JSON.stringify(
            {
              account: account.username,
              model: previewModel,
              cape: activeCape,
              skin: dataUrl,
              presets: presets.map((preset) => ({
                name: preset.name,
                model: preset.model,
                cape: preset.cape,
                skin: preset.skinDataUrl,
                savedAt: new Date(preset.at).toISOString(),
              })),
            },
            null,
            2,
          ),
        );
      }
      toast.success(t("accounts.skinExported"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setExportBusy(false);
    }
  }

  const data = skin.data;
  const activeCape = data?.activeCape ?? null;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-3xl">
        <DialogHeader>
          <DialogTitle>{t("accounts.skinEditor")}</DialogTitle>
          <DialogDescription>{account?.username}</DialogDescription>
        </DialogHeader>

        {account && !isMicrosoft ? (
          <div className="space-y-2">
            <div className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-700 dark:text-amber-300">
              <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
              <span>
                {t(
                  lunexSkins
                    ? "accounts.offlineSkinGlobalNotice"
                    : "accounts.offlineSkinDisabled",
                )}
              </span>
            </div>
            {lunexSkins && data?.lunexPublished ? (
              <div className="flex items-start gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-xs text-emerald-700 dark:text-emerald-300">
                <Check className="mt-0.5 h-4 w-4 shrink-0" />
                <span>{t("accounts.lunexSkinPublished")}</span>
              </div>
            ) : null}
            {lunexSkins && data?.lunexMessage ? (
              <div className="flex items-start gap-2 rounded-lg border border-destructive/30 bg-destructive/5 p-3 text-xs text-destructive">
                <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
                <span>{data.lunexMessage}</span>
              </div>
            ) : null}
            {lunexSkins && !account.lunexAccountId ? (
              <div className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-700 dark:text-amber-300">
                <KeyRound className="mt-0.5 h-4 w-4 shrink-0" />
                <span>{t("accounts.lunexLinkHint")}</span>
              </div>
            ) : null}
          </div>
        ) : null}

        {!account ? (
          <p className="rounded-lg border border-border/70 bg-muted/40 p-3 text-sm text-muted-foreground">
            {t("accounts.offlineSkinHint")}
          </p>
        ) : (
          <div className="grid gap-5 sm:grid-cols-[280px_1fr]">
            <div className="flex flex-col items-center gap-2 rounded-xl border border-border/70 bg-muted/30 p-3">
              <canvas
                ref={canvasRef}
                className="h-[320px] w-[260px] max-w-full"
                width={260}
                height={320}
              />
              {viewerError ? (
                <p className="text-center text-[11px] text-muted-foreground">{viewerError}</p>
              ) : null}
              <p className="text-center text-[11px] text-muted-foreground">
                {previewSkin ? t("accounts.skin") : t("common.unknown")}
              </p>
            </div>

            <div className="space-y-5">
              {skin.isError ? (
                <div className="flex items-start gap-2 rounded-lg border border-destructive/30 bg-destructive/5 p-3 text-xs text-destructive">
                  <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
                  {errorText(t, skin.error)}
                </div>
              ) : null}

              <div className="space-y-2">
                <Label>{t("accounts.skinByName")}</Label>
                <div className="flex gap-1.5">
                  <Input
                    value={lookupName}
                    onChange={(event) => setLookupName(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") void findSkin();
                    }}
                    placeholder={t("accounts.skinByNameHint")}
                    className="font-mono text-xs"
                  />
                  <Button
                    variant="secondary"
                    size="icon"
                    loading={lookupBusy}
                    onClick={() => void findSkin()}
                    aria-label={t("accounts.findSkin")}
                    title={t("accounts.findSkin")}
                  >
                    <Search className="h-4 w-4" />
                  </Button>
                </div>
                {lookup && !lookupBusy ? (
                  lookup.found && lookup.skinDataUrl ? (
                    <p className="flex items-center gap-1.5 text-[11px] font-semibold text-primary">
                      <Check className="h-3.5 w-3.5" />
                      {t("accounts.skinFound", { name: lookup.name })}
                    </p>
                  ) : (
                    <p className="text-[11px] text-muted-foreground">
                      {lookup.message ?? t("accounts.skinNotFound")}
                    </p>
                  )
                ) : (
                  <p className="text-[11px] text-muted-foreground">
                    {t("accounts.skinByNameHint")}
                  </p>
                )}
                <Button
                  variant="outline"
                  size="sm"
                  className="w-full"
                  disabled={!lookup?.skinDataUrl}
                  loading={busy}
                  onClick={() => void applyFoundSkin()}
                >
                  <UserRoundSearch className="h-3.5 w-3.5" />
                  {t("accounts.applySkin")}
                </Button>
              </div>

              <div className="space-y-2">
                <Label>{t("accounts.skinModel")}</Label>
                <Select value={previewModel} onValueChange={setPreviewModel}>
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="classic">{t("accounts.classic")}</SelectItem>
                    <SelectItem value="slim">{t("accounts.slim")}</SelectItem>
                  </SelectContent>
                </Select>
                <Button
                  variant="outline"
                  size="sm"
                  className="w-full"
                  loading={busy}
                  onClick={() => void uploadSkin()}
                >
                  <ImagePlus className="h-3.5 w-3.5" />
                  {t("accounts.uploadSkin")}
                </Button>
                <p className="text-[11px] text-muted-foreground">
                  {t("accounts.chooseSkinFile")} · PNG 64×64
                </p>
                {!isMicrosoft ? (
                  <p className="rounded-lg bg-muted/40 p-2.5 text-[11px] text-muted-foreground">
                    {t("accounts.offlineSkinDesc")}
                  </p>
                ) : null}
              </div>

              <div className="space-y-2">
                <Label>{t("accounts.gallery")}</Label>
                {gallery.length === 0 ? (
                  <p className="text-[11px] text-muted-foreground">
                    {galleryBusy
                      ? t("accounts.galleryLoading")
                      : galleryError
                        ? t("accounts.galleryUnavailable")
                        : t("accounts.galleryEmpty")}
                  </p>
                ) : (
                  <div className="grid grid-cols-4 gap-2">
                    {gallery.map((item) => (
                      <button
                        key={`${item.id}:${item.hash}`}
                        type="button"
                        disabled={busy}
                        onClick={() => void applyGallery(item)}
                        title={`${item.name} · ${
                          item.model === "slim" ? t("accounts.slim") : t("accounts.classic")
                        }`}
                        className="group relative aspect-square overflow-hidden rounded-lg border border-border/70 bg-muted/40 p-1 transition-colors hover:border-primary/50 hover:bg-accent disabled:opacity-60"
                      >
                        <img
                          src={item.textureUrl}
                          alt={item.name}
                          className="h-full w-full object-contain [image-rendering:pixelated]"
                          loading="lazy"
                        />
                        <span className="absolute inset-x-0 bottom-0 truncate bg-background/80 px-1 py-0.5 text-[10px] font-medium">
                          {item.name}
                        </span>
                      </button>
                    ))}
                  </div>
                )}
                {galleryCursor ? (
                  <Button
                    variant="outline"
                    size="sm"
                    className="w-full"
                    loading={galleryBusy}
                    onClick={() => void loadMoreGallery()}
                  >
                    {t("accounts.galleryMore")}
                  </Button>
                ) : null}
              </div>

              {isMicrosoft ? (
                <div className="space-y-2">
                  <Label>{t("accounts.cape")}</Label>
                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() => void applyCape(null)}
                      className={cn(
                        "flex h-16 items-center justify-center rounded-lg border text-xs transition-colors",
                        !activeCape
                          ? "border-primary/40 bg-primary/10 text-primary"
                          : "border-border/70 bg-card hover:bg-accent",
                      )}
                    >
                      {t("accounts.noCape")}
                    </button>
                    {(data?.capes ?? []).map((cape) => {
                      const active = activeCape === cape.id;
                      return (
                        <button
                          key={cape.id}
                          type="button"
                          onClick={() => void applyCape(cape.id)}
                          className={cn(
                            "relative flex h-16 items-center justify-center overflow-hidden rounded-lg border bg-muted/40 transition-colors",
                            active
                              ? "border-primary/50 ring-1 ring-primary/30"
                              : "border-border/70 hover:bg-accent",
                          )}
                          title={cape.alias ?? cape.id}
                        >
                          <img
                            src={cape.url}
                            alt={cape.alias ?? t("accounts.cape")}
                            className="h-full w-full object-contain p-1"
                            loading="lazy"
                          />
                          {active ? (
                            <span className="absolute right-1 top-1 flex h-4 w-4 items-center justify-center rounded-full bg-primary text-primary-foreground">
                              <Check className="h-2.5 w-2.5" />
                            </span>
                          ) : null}
                        </button>
                      );
                    })}
                  </div>
                  {(data?.capes ?? []).length === 0 ? (
                    <p className="text-[11px] text-muted-foreground">
                      {t("accounts.noCape")}
                    </p>
                  ) : null}
                </div>
              ) : (
                <p className="text-[11px] text-muted-foreground">
                  {t("accounts.offlineSkinCapeNote")}
                </p>
              )}

              <div className="space-y-2">
                <Label className="flex items-center gap-1.5">
                  <History className="h-3.5 w-3.5 text-primary" />
                  {t("accounts.presets")}
                </Label>
                <div className="flex gap-1.5">
                  <Input
                    value={presetName}
                    onChange={(event) => setPresetName(event.target.value)}
                    placeholder={t("accounts.presetName")}
                    className="text-xs"
                  />
                  <Button
                    variant="secondary"
                    size="icon"
                    loading={exportBusy}
                    onClick={() => void savePreset()}
                    aria-label={t("accounts.savePreset")}
                    title={t("accounts.savePreset")}
                  >
                    <Save className="h-4 w-4" />
                  </Button>
                </div>
                {presets.length === 0 ? (
                  <p className="text-[11px] text-muted-foreground">
                    {t("accounts.presetsHint")}
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {presets.map((preset) => (
                      <div
                        key={preset.id}
                        className="flex items-center gap-2 rounded-lg border border-border/70 bg-card p-2"
                      >
                        <img
                          src={preset.skinDataUrl}
                          alt=""
                          className="h-8 w-8 shrink-0 rounded bg-muted object-cover"
                        />
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-xs font-semibold">{preset.name}</p>
                          <p className="text-[10px] text-muted-foreground">
                            {preset.model === "slim" ? t("accounts.slim") : t("accounts.classic")}
                          </p>
                        </div>
                        <Button
                          variant="outline"
                          size="sm"
                          loading={busy}
                          onClick={() => void applyPreset(preset)}
                        >
                          {t("accounts.revert")}
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          className="text-muted-foreground hover:text-destructive"
                          onClick={() => removePreset(preset.id)}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div className="space-y-2">
                <Label>{t("accounts.exportSkin")}</Label>
                <div className="flex gap-1.5">
                  <Button
                    variant="outline"
                    size="sm"
                    className="flex-1"
                    loading={exportBusy}
                    onClick={() => void exportSkin("png")}
                  >
                    <Download className="h-3.5 w-3.5" />
                    PNG
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    className="flex-1"
                    loading={exportBusy}
                    onClick={() => void exportSkin("json")}
                  >
                    <Download className="h-3.5 w-3.5" />
                    JSON
                  </Button>
                </div>
              </div>
            </div>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}

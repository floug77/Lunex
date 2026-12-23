import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  Gauge,
  Monitor,
  RotateCcw,
  Save,
  Scale,
  Sparkles,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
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
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { useGameStore } from "@/stores/game";
import type { GameOptions, Instance } from "@/types";

const PRESETS = [
  { id: "performance", icon: Gauge, labelKey: "detail.options.presetPerformance" },
  { id: "balanced", icon: Scale, labelKey: "detail.options.presetBalanced" },
  { id: "quality", icon: Sparkles, labelKey: "detail.options.presetQuality" },
] as const;

export function OptionsTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const running = useGameStore(
    (state) => state.running && state.instanceId === instance.id,
  );
  const [options, setOptions] = useState<GameOptions | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [resetOpen, setResetOpen] = useState(false);

  const query = useQuery({
    queryKey: ["game-options", instance.id],
    queryFn: () => api.getGameOptions(instance.id),
  });

  useEffect(() => {
    if (query.data) setOptions(query.data);
  }, [query.data]);

  function applyResult(saved: GameOptions) {
    queryClient.setQueryData(["game-options", instance.id], saved);
    setOptions(saved);
  }

  function patch(partial: Partial<GameOptions>) {
    setOptions((current) => (current ? { ...current, ...partial } : current));
  }

  async function save() {
    if (!options) return;
    setBusy("save");
    try {
      const saved = await api.saveGameOptions(instance.id, options);
      applyResult(saved);
      toast.success(t("detail.options.saved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function applyPreset(preset: string) {
    setBusy(preset);
    try {
      const saved = await api.applyGameOptionsPreset(instance.id, preset);
      applyResult(saved);
      const key = PRESETS.find((item) => item.id === preset)?.labelKey;
      toast.success(
        key
          ? t("detail.options.presetApplied", { preset: t(key) })
          : t("detail.options.saved"),
      );
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function reset() {
    setBusy("reset");
    try {
      const saved = await api.resetGameOptions(instance.id);
      applyResult(saved);
      setResetOpen(false);
      toast.success(t("detail.options.resetDone"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  if (query.isPending || !options) {
    return <p className="text-sm text-muted-foreground">{t("common.loading")}</p>;
  }

  const disabled = running || busy !== null;
  const maxFpsLabel =
    options.maxFps === 0
      ? t("detail.options.maxFpsUnlimited")
      : String(options.maxFps);

  return (
    <div className="space-y-4">
      {running ? (
        <Card className="border-amber-500/30 bg-amber-500/[0.05]">
          <CardContent className="flex items-start gap-2.5 p-3">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
            <div className="min-w-0">
              <p className="text-xs font-medium text-amber-700 dark:text-amber-400">
                {t("detail.options.runningTitle")}
              </p>
              <p className="mt-0.5 text-[11px] text-muted-foreground">
                {t("detail.options.runningDesc")}
              </p>
            </div>
          </CardContent>
        </Card>
      ) : null}

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Sparkles className="h-4 w-4 text-primary" />
            {t("detail.options.presets")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <p className="text-[11px] text-muted-foreground">
            {t("detail.options.presetsDesc")}
          </p>
          <div className="flex flex-wrap gap-2">
            {PRESETS.map(({ id, icon: Icon, labelKey }) => (
              <Button
                key={id}
                variant="outline"
                size="sm"
                disabled={disabled}
                loading={busy === id}
                onClick={() => void applyPreset(id)}
              >
                <Icon className="h-3.5 w-3.5" />
                {t(labelKey)}
              </Button>
            ))}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Monitor className="h-4 w-4 text-primary" />
            {t("detail.options.display")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.renderDistance")}</Label>
              <span className="text-muted-foreground">{options.renderDistance}</span>
            </div>
            <Slider
              value={[options.renderDistance]}
              min={2}
              max={32}
              step={1}
              disabled={disabled}
              onValueChange={(value) => patch({ renderDistance: value[0] ?? 12 })}
            />
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.simulationDistance")}</Label>
              <span className="text-muted-foreground">
                {options.simulationDistance}
              </span>
            </div>
            <Slider
              value={[options.simulationDistance]}
              min={5}
              max={32}
              step={1}
              disabled={disabled}
              onValueChange={(value) =>
                patch({ simulationDistance: value[0] ?? 12 })
              }
            />
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label>{t("detail.options.graphicsMode")}</Label>
              <Select
                value={options.graphicsMode}
                disabled={disabled}
                onValueChange={(value) => patch({ graphicsMode: value })}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="fast">
                    {t("detail.options.graphicsFast")}
                  </SelectItem>
                  <SelectItem value="fancy">
                    {t("detail.options.graphicsFancy")}
                  </SelectItem>
                  <SelectItem value="fabulous">
                    {t("detail.options.graphicsFabulous")}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label>{t("detail.options.particles")}</Label>
              <Select
                value={String(options.particles)}
                disabled={disabled}
                onValueChange={(value) => patch({ particles: Number(value) })}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="0">{t("detail.options.particlesAll")}</SelectItem>
                  <SelectItem value="1">
                    {t("detail.options.particlesDecreased")}
                  </SelectItem>
                  <SelectItem value="2">
                    {t("detail.options.particlesMinimal")}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.guiScale")}</Label>
            </div>
            <Select
              value={String(options.guiScale)}
              disabled={disabled}
              onValueChange={(value) => patch({ guiScale: Number(value) })}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="0">{t("detail.options.guiScaleAuto")}</SelectItem>
                <SelectItem value="1">{t("detail.options.guiScaleSmall")}</SelectItem>
                <SelectItem value="2">
                  {t("detail.options.guiScaleNormal")}
                </SelectItem>
                <SelectItem value="3">{t("detail.options.guiScaleLarge")}</SelectItem>
                <SelectItem value="4">
                  {t("detail.options.guiScaleExtraLarge")}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.brightness")}</Label>
              <span className="text-muted-foreground">
                {Math.round(options.brightness * 100)}%
              </span>
            </div>
            <Slider
              value={[options.brightness]}
              min={0}
              max={1}
              step={0.01}
              disabled={disabled}
              onValueChange={(value) => patch({ brightness: value[0] ?? 0.5 })}
            />
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.fov")}</Label>
              <span className="text-muted-foreground">{Math.round(options.fov)}°</span>
            </div>
            <Slider
              value={[options.fov]}
              min={30}
              max={110}
              step={1}
              disabled={disabled}
              onValueChange={(value) => patch({ fov: value[0] ?? 70 })}
            />
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Gauge className="h-4 w-4 text-primary" />
            {t("detail.options.performance")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.maxFps")}</Label>
              <span className="text-muted-foreground">{maxFpsLabel}</span>
            </div>
            <Slider
              value={[options.maxFps]}
              min={0}
              max={260}
              step={5}
              disabled={disabled}
              onValueChange={(value) => patch({ maxFps: value[0] ?? 120 })}
            />
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between text-sm">
              <Label>{t("detail.options.mipmap")}</Label>
              <span className="text-muted-foreground">{options.mipmapLevels}</span>
            </div>
            <Slider
              value={[options.mipmapLevels]}
              min={0}
              max={4}
              step={1}
              disabled={disabled}
              onValueChange={(value) => patch({ mipmapLevels: value[0] ?? 4 })}
            />
          </div>
          <div className="flex items-center justify-between gap-3 rounded-2xl bg-muted/40 p-3">
            <Label className="cursor-pointer">{t("detail.options.clouds")}</Label>
            <Switch
              checked={options.clouds}
              disabled={disabled}
              onCheckedChange={(checked) => patch({ clouds: checked })}
            />
          </div>
          <div className="flex items-center justify-between gap-3 rounded-2xl bg-muted/40 p-3">
            <Label className="cursor-pointer">{t("detail.options.vsync")}</Label>
            <Switch
              checked={options.enableVsync}
              disabled={disabled}
              onCheckedChange={(checked) => patch({ enableVsync: checked })}
            />
          </div>
        </CardContent>
      </Card>

      <div className="space-y-2 rounded-2xl bg-muted/30 p-3">
        <p className="text-[11px] leading-snug text-muted-foreground">
          {t("detail.options.backupHint")}
        </p>
        {!options.hasFile ? (
          <p className="text-[11px] leading-snug text-muted-foreground">
            {t("detail.options.noFile")}
          </p>
        ) : null}
      </div>

      <div className="flex flex-wrap items-center justify-end gap-2">
        <Button
          variant="outline"
          size="sm"
          disabled={disabled}
          onClick={() => setResetOpen(true)}
        >
          <RotateCcw className="h-3.5 w-3.5" />
          {t("detail.options.reset")}
        </Button>
        <Button
          size="sm"
          disabled={disabled}
          loading={busy === "save"}
          onClick={() => void save()}
        >
          <Save className="h-3.5 w-3.5" />
          {t("detail.options.save")}
        </Button>
      </div>

      <ConfirmDialog
        open={resetOpen}
        onOpenChange={setResetOpen}
        title={t("detail.options.resetConfirm")}
        description={t("detail.options.resetDesc")}
        confirmLabel={t("common.reset")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy === "reset"}
        onConfirm={() => void reset()}
      />
    </div>
  );
}

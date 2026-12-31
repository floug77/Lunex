import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import {
  AlertTriangle,
  ChevronRight,
  FolderOpen,
  ScrollText,
  Settings2,
  Sparkles,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import {
  formatDate,
  formatPlaytime,
  loaderLabel,
} from "@/lib/format";
import type { Instance } from "@/types";

interface OverviewTabProps {
  instance: Instance;
  onChangeTab: (tab: string) => void;
}

export function OverviewTab({ instance, onChangeTab }: OverviewTabProps) {
  const { t } = useTranslation();
  const crash = useQuery({
    queryKey: ["crash-report", instance.id],
    queryFn: () => api.latestCrashReport(instance.id),
    staleTime: 30_000,
  });

  const hints = crash.data?.hints ?? [];

  return (
    <div className="grid gap-4 lg:grid-cols-3">
      <Card className="lg:col-span-2">
        <CardHeader>
          <CardTitle>{t("detail.tab.overview")}</CardTitle>
        </CardHeader>
        <CardContent className="grid gap-x-6 gap-y-4 sm:grid-cols-2">
          <Info label={t("common.version")} value={instance.gameVersion} />
          <Info
            label={t("detail.settings.loader")}
            value={`${loaderLabel(instance.loader.type)}${
              instance.loader.version ? ` ${instance.loader.version}` : ""
            }`}
          />
          <Info label={t("detail.versionId")} value={instance.versionId} mono />
          <Info
            label={t("instances.group")}
            value={instance.group ?? t("instances.noGroup")}
          />
          <Info
            label={t("detail.playtime")}
            value={formatPlaytime(instance.playTimeSecs)}
          />
          <Info
            label={t("detail.created")}
            value={formatDate(instance.createdAt)}
          />
          <Info
            label={t("detail.settings.minMemory")}
            value={`${instance.settings.memoryMinMb} ${t("common.mb")}`}
          />
          <Info
            label={t("detail.settings.maxMemory")}
            value={`${instance.settings.memoryMaxMb} ${t("common.mb")}`}
          />
          <Info
            label={t("detail.settings.preset")}
            value={t(
              `detail.settings.preset.${instance.settings.performancePreset || "balanced"}`,
            )}
          />
          <Info
            label={t("detail.settings.autoBackup")}
            value={
              instance.settings.autoBackupSaves
                ? t("common.enabled")
                : t("common.disabled")
            }
          />
          <Info
            label={t("detail.settings.java")}
            value={instance.settings.javaPath || t("settings.autoDetect")}
            mono
            className="sm:col-span-2"
          />
          <Info
            label={t("detail.settings.resolution")}
            value={`${instance.settings.width} × ${instance.settings.height}${
              instance.settings.fullscreen
                ? ` · ${t("detail.settings.fullscreen")}`
                : ""
            }`}
          />
          <Info
            label={t("detail.lastPlayed")}
            value={
              instance.lastPlayed ? formatDate(instance.lastPlayed) : t("common.never")
            }
          />
        </CardContent>
      </Card>

      <div className="space-y-4">
        <Card>
          <CardHeader>
            <CardTitle>{t("detail.quickActions")}</CardTitle>
          </CardHeader>
          <CardContent className="grid gap-2">
            <Button
              variant="outline"
              className="justify-start"
              onClick={() =>
                void api
                  .openInstanceFolder(instance.id)
                  .catch((error) => toastError(t, error))
              }
            >
              <FolderOpen className="h-4 w-4" />
              {t("detail.openFolder")}
            </Button>
            <Button
              variant="outline"
              className="justify-start"
              onClick={() => onChangeTab("mods")}
            >
              <Sparkles className="h-4 w-4" />
              {t("detail.tab.mods")}
              <ChevronRight className="ml-auto h-4 w-4" />
            </Button>
            <Button
              variant="outline"
              className="justify-start"
              onClick={() => onChangeTab("logs")}
            >
              <ScrollText className="h-4 w-4" />
              {t("detail.tab.logs")}
              <ChevronRight className="ml-auto h-4 w-4" />
            </Button>
            <Button
              variant="outline"
              className="justify-start"
              onClick={() => onChangeTab("settings")}
            >
              <Settings2 className="h-4 w-4" />
              {t("common.settings")}
              <ChevronRight className="ml-auto h-4 w-4" />
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex-row items-center justify-between space-y-0">
            <CardTitle>{t("detail.crashHints")}</CardTitle>
            <AlertTriangle className="h-4 w-4 text-muted-foreground" />
          </CardHeader>
          <CardContent className="space-y-2">
            {crash.isPending ? (
              <p className="text-xs text-muted-foreground">{t("common.loading")}</p>
            ) : hints.length === 0 ? (
              <p className="text-xs text-muted-foreground">{t("detail.noCrash")}</p>
            ) : (
              hints.map((hint, index) => (
                <div
                  key={`${hint.code}-${index}`}
                  className="rounded-2xl bg-secondary-container/60 p-3"
                >
                  <p className="text-xs font-bold text-secondary-on-container">
                    {t(`crash.${hint.code}.title`, { defaultValue: t("crash.unknown.title") })}
                  </p>
                  <p className="mt-0.5 text-xs font-medium text-muted-foreground">
                    {t(`crash.${hint.code}.message`, { defaultValue: t("crash.unknown.message") })}
                  </p>
                </div>
              ))
            )}
            {crash.data?.content ? (
              <details className="group overflow-hidden rounded-2xl bg-surface-low">
                <summary className="cursor-pointer list-none px-3 py-2.5 text-xs font-bold text-muted-foreground">
                  {t("detail.gameLog")}
                </summary>
                <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words border-t border-outline-variant/60 p-3 font-mono text-[11px] leading-5 scrollbar-thin">
                  {crash.data.content.slice(0, 8000)}
                </pre>
              </details>
            ) : null}
            {crash.data?.path ? (
              <Badge variant="outline" className="max-w-full truncate">
                {crash.data.path.split(/[\\/]/).pop()}
              </Badge>
            ) : null}
          </CardContent>
        </Card>
      </div>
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
      <p
        className={`mt-0.5 break-words text-sm ${mono ? "font-mono text-xs" : ""}`}
        title={value}
      >
        {value}
      </p>
    </div>
  );
}

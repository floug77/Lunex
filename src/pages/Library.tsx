import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  ArchiveRestore,
  Camera,
  FolderOpen,
  Globe2,
  ScrollText,
  Search,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { PageHeader } from "@/components/common/PageHeader";
import { EmptyState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatBytes, relativeTime } from "@/lib/format";
import { useAppStore } from "@/stores/app";

type LibraryTab = "worlds" | "backups" | "screenshots" | "logs";

interface LibraryItem {
  key: string;
  instanceId: string;
  instanceName: string;
  label: string;
  size?: number;
  date?: number;
  folder?: string;
  path?: string;
}

export default function Library() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const instances = useAppStore((state) => state.instances);
  const [tab, setTab] = useState<LibraryTab>("worlds");
  const [query, setQuery] = useState("");

  const library = useQuery({
    queryKey: ["library", instances.map((item) => item.id).join(",")],
    enabled: instances.length > 0,
    staleTime: 20_000,
    queryFn: async () => {
      const results = await Promise.all(
        instances.map(async (instance) => {
          const [worlds, backups, screenshots, logs] = await Promise.all([
            api.listWorlds(instance.id).catch(() => []),
            api.listWorldBackups(instance.id).catch(() => []),
            api.listScreenshots(instance.id).catch(() => []),
            api.listLogs(instance.id).catch(() => []),
          ]);
          return { instance, worlds, backups, screenshots, logs };
        }),
      );
      return results;
    },
  });

  const tabs: { value: LibraryTab; label: string; icon: typeof Globe2 }[] = [
    { value: "worlds", label: t("library.worlds"), icon: Globe2 },
    { value: "backups", label: t("library.backups"), icon: ArchiveRestore },
    { value: "screenshots", label: t("library.screenshots"), icon: Camera },
    { value: "logs", label: t("library.logs"), icon: ScrollText },
  ];

  const items = useMemo<LibraryItem[]>(() => {
    const data = library.data ?? [];
    if (tab === "worlds") {
      return data.flatMap(({ instance, worlds }) =>
        worlds.map((world) => ({
          key: `${instance.id}:world:${world.folder}`,
          instanceId: instance.id,
          instanceName: instance.name,
          label: world.name,
          size: world.size,
          date: world.lastPlayed ?? world.lastModified,
          folder: world.folder,
        })),
      );
    }
    if (tab === "backups") {
      return data.flatMap(({ instance, backups }) =>
        backups.map((backup) => ({
          key: `${instance.id}:backup:${backup.fileName}`,
          instanceId: instance.id,
          instanceName: instance.name,
          label: backup.fileName,
          size: backup.size,
          date: backup.modified,
          folder: backup.fileName,
        })),
      );
    }
    if (tab === "screenshots") {
      return data.flatMap(({ instance, screenshots }) =>
        screenshots.map((shot) => ({
          key: `${instance.id}:shot:${shot.path}`,
          instanceId: instance.id,
          instanceName: instance.name,
          label: shot.name,
          size: shot.size,
          date: shot.modified,
          path: shot.path,
        })),
      );
    }
    return data.flatMap(({ instance, logs }) =>
      logs.map((log) => ({
        key: `${instance.id}:log:${log.path}`,
        instanceId: instance.id,
        instanceName: instance.name,
        label: log.name,
        size: log.size,
        date: log.modified,
        path: log.path,
      })),
    );
  }, [library.data, tab]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return items;
    return items.filter(
      (item) =>
        item.label.toLowerCase().includes(needle) ||
        item.instanceName.toLowerCase().includes(needle),
    );
  }, [items, query]);

  const grouped = useMemo(() => {
    const map = new Map<string, LibraryItem[]>();
    for (const item of filtered) {
      const list = map.get(item.instanceId) ?? [];
      list.push(item);
      map.set(item.instanceId, list);
    }
    return map;
  }, [filtered]);

  async function reveal(item: LibraryItem) {
    try {
      if (item.path) await api.openPath(item.path);
      else await api.openInstanceFolder(item.instanceId);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function remove(item: LibraryItem) {
    try {
      if (tab === "worlds" && item.folder) {
        await api.deleteWorld(item.instanceId, item.folder);
      } else if (tab === "backups" && item.folder) {
        await api.deleteWorldBackup(item.instanceId, item.folder);
      } else {
        return;
      }
      await library.refetch();
      toast.success(t("common.success"));
    } catch (error) {
      toastError(t, error);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-5 px-6 pb-10 pt-5">
      <PageHeader
        title={t("library.title")}
        description={t("library.subtitle")}
        actions={
          <Button variant="outline" onClick={() => void library.refetch()}>
            <FolderOpen className="h-4 w-4" />
            {t("common.refresh")}
          </Button>
        }
      />

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center">
        <Segmented
          value={tab}
          onChange={(value) => setTab(value as LibraryTab)}
          options={tabs.map((entry) => ({
            value: entry.value,
            label: entry.label,
            icon: entry.icon,
          }))}
        />
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("library.search")}
            className="pl-11"
          />
        </div>
      </div>

      {instances.length === 0 ? (
        <EmptyState
          icon={Globe2}
          title={t("library.noInstances")}
          description={t("library.noInstancesDesc")}
          action={
            <Button onClick={() => navigate("/instances?create=1")}>
              {t("instances.create")}
            </Button>
          }
        />
      ) : library.isPending ? (
        <div className="space-y-2">
          {[0, 1, 2].map((index) => (
            <div
              key={index}
              className="h-[68px] animate-pulse rounded-2xl bg-surface-low"
            />
          ))}
        </div>
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={Search}
          title={t("library.empty")}
          description={t("library.emptyDesc")}
        />
      ) : (
        <div className="space-y-5">
          {Array.from(grouped.entries()).map(([instanceId, list]) => (
            <section key={instanceId} className="space-y-2">
              <div className="flex items-center gap-2 px-1">
                <button
                  type="button"
                  onClick={() => navigate(`/instances/${instanceId}`)}
                  className="text-sm font-extrabold hover:text-primary"
                >
                  {list[0].instanceName}
                </button>
                <Badge variant="secondary" className="px-2 py-0 text-[10px]">
                  {list.length}
                </Badge>
              </div>
              <div className="space-y-1.5">
                {list.map((item) => (
                  <div
                    key={item.key}
                    className="flex flex-wrap items-center gap-2 rounded-2xl bg-card p-3 text-xs transition-colors hover:bg-surface-high"
                  >
                    <span className="min-w-0 flex-1 truncate text-sm font-semibold">
                      {item.label}
                    </span>
                    {item.size !== undefined ? (
                      <span className="text-[11px] text-muted-foreground">
                        {formatBytes(item.size)}
                      </span>
                    ) : null}
                    {item.date ? (
                      <span className="text-[11px] text-muted-foreground">
                        {relativeTime(item.date)}
                      </span>
                    ) : null}
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      title={t("library.open")}
                      onClick={() => void reveal(item)}
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                    </Button>
                    {tab === "worlds" || tab === "backups" ? (
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        className="text-destructive"
                        title={t("library.delete")}
                        onClick={() => void remove(item)}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    ) : null}
                  </div>
                ))}
              </div>
            </section>
          ))}
        </div>
      )}
    </div>
  );
}

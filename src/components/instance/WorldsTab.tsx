import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Clock3,
  FolderOpen,
  Globe2,
  HardDriveDownload,
  RotateCcw,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/common/EmptyState";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatBytes, formatDate } from "@/lib/format";
import { useImageSrc } from "@/lib/useImage";
import { useAppStore } from "@/stores/app";
import type { Instance, WorldBackup, WorldEntry } from "@/types";

function WorldIcon({ world }: { world: WorldEntry }) {
  const src = useImageSrc(world.icon);
  return (
    <div className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-muted">
      {src ? (
        <img src={src} alt="" className="h-full w-full object-cover" />
      ) : (
        <Globe2 className="h-4 w-4 text-muted-foreground" />
      )}
    </div>
  );
}

export function WorldsTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const dataDir = useAppStore((state) => state.system?.dataDir ?? "");
  const [busy, setBusy] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<WorldEntry | null>(null);
  const [restoreTarget, setRestoreTarget] = useState<WorldBackup | null>(null);
  const [backupDeleteTarget, setBackupDeleteTarget] = useState<WorldBackup | null>(null);

  const worlds = useQuery({
    queryKey: ["worlds", instance.id],
    queryFn: () => api.listWorlds(instance.id),
  });

  const backups = useQuery({
    queryKey: ["world-backups", instance.id],
    queryFn: () => api.listWorldBackups(instance.id),
  });

  async function backup(world: WorldEntry) {
    setBusy(world.folder);
    try {
      await api.backupWorld(instance.id, world.folder);
      await backups.refetch();
      toast.success(t("detail.worlds.backedUp"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function remove() {
    if (!deleteTarget) return;
    setBusy(deleteTarget.folder);
    try {
      await api.deleteWorld(instance.id, deleteTarget.folder);
      await worlds.refetch();
      setDeleteTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function restore() {
    if (!restoreTarget) return;
    setBusy(restoreTarget.fileName);
    try {
      await api.restoreWorldBackup(instance.id, restoreTarget.fileName);
      await worlds.refetch();
      await queryClient.invalidateQueries({ queryKey: ["worlds", instance.id] });
      toast.success(t("detail.worlds.restored"));
      setRestoreTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  async function removeBackup() {
    if (!backupDeleteTarget) return;
    setBusy(backupDeleteTarget.fileName);
    try {
      await api.deleteWorldBackup(instance.id, backupDeleteTarget.fileName);
      await backups.refetch();
      toast.success(t("common.deleted"));
      setBackupDeleteTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(null);
    }
  }

  function openFolder(world: WorldEntry) {
    if (!dataDir) return;
    void api
      .openPath(`${dataDir}/instances/${instance.id}/minecraft/saves/${world.folder}`)
      .catch((error) => toastError(t, error));
  }

  const backupList = backups.data ?? [];

  if (worlds.isPending) {
    return <p className="text-sm text-muted-foreground">{t("common.loading")}</p>;
  }

  if ((worlds.data?.length ?? 0) === 0) {
    return (
      <div className="space-y-4">
        <EmptyState
          icon={Globe2}
          title={t("detail.worlds.empty")}
          description={t("detail.worlds.emptyDesc")}
        />
        {backupList.length > 0 ? (
          <Card>
            <CardHeader className="pb-3">
              <CardTitle className="flex items-center gap-2 text-sm">
                <Clock3 className="h-4 w-4 text-primary" />
                {t("detail.worlds.backups")}
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-2">
              {backupList.map((entry) => (
                <div
                  key={entry.fileName}
                  className="flex flex-col gap-2 rounded-[18px] bg-card p-3 sm:flex-row sm:items-center"
                >
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{entry.fileName}</p>
                    <p className="truncate text-[11px] text-muted-foreground">
                      {formatBytes(entry.size)} · {formatDate(entry.modified)}
                    </p>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <Button
                      variant="outline"
                      size="sm"
                      loading={busy === entry.fileName}
                      onClick={() => setRestoreTarget(entry)}
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      {t("detail.worlds.restore")}
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      className="text-muted-foreground hover:text-destructive"
                      onClick={() => setBackupDeleteTarget(entry)}
                    >
                      <Trash2 className="h-4 w-4" />
                    </Button>
                  </div>
                </div>
              ))}
            </CardContent>
          </Card>
        ) : null}

        <ConfirmDialog
          open={!!restoreTarget}
          onOpenChange={(openState) => !openState && setRestoreTarget(null)}
          title={t("detail.worlds.restoreConfirm")}
          description={t("detail.worlds.restoreDesc")}
          confirmLabel={t("detail.worlds.restore")}
          cancelLabel={t("common.cancel")}
          loading={busy === restoreTarget?.fileName}
          onConfirm={() => void restore()}
        />
        <ConfirmDialog
          open={!!backupDeleteTarget}
          onOpenChange={(openState) => !openState && setBackupDeleteTarget(null)}
          title={t("detail.worlds.deleteBackupConfirm")}
          description={t("detail.worlds.deleteBackupDesc")}
          confirmLabel={t("common.delete")}
          cancelLabel={t("common.cancel")}
          destructive
          loading={busy === backupDeleteTarget?.fileName}
          onConfirm={() => void removeBackup()}
        />
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div className="space-y-2">
        {worlds.data!.map((world) => (
          <div
            key={world.folder}
            className="flex flex-col gap-3 rounded-[20px] bg-card p-3 sm:flex-row sm:items-center"
          >
            <div className="flex min-w-0 flex-1 items-center gap-3">
              <WorldIcon world={world} />
              <div className="min-w-0">
                <div className="flex items-center gap-1.5">
                  <p className="truncate text-sm font-medium">{world.name}</p>
                  {world.hardcore ? (
                    <Badge variant="destructive" className="text-[10px]">
                      {t("detail.worlds.hardcore")}
                    </Badge>
                  ) : null}
                </div>
                <p className="truncate text-[11px] text-muted-foreground">
                  {world.folder} · {formatBytes(world.size)}
                  {world.gameMode ? ` · ${world.gameMode}` : ""}
                  {world.lastPlayed ? ` · ${formatDate(world.lastPlayed)}` : ""}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-1.5">
              <Button variant="outline" size="sm" onClick={() => openFolder(world)}>
                <FolderOpen className="h-3.5 w-3.5" />
                {t("common.openFolder")}
              </Button>
              <Button
                variant="outline"
                size="sm"
                onClick={() => void backup(world)}
                loading={busy === world.folder && !deleteTarget}
              >
                <HardDriveDownload className="h-3.5 w-3.5" />
                {t("detail.worlds.backup")}
              </Button>
              <Button
                variant="ghost"
                size="icon-sm"
                className="text-muted-foreground hover:text-destructive"
                onClick={() => setDeleteTarget(world)}
              >
                <Trash2 className="h-4 w-4" />
              </Button>
            </div>
          </div>
        ))}
      </div>

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Clock3 className="h-4 w-4 text-primary" />
            {t("detail.worlds.backups")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          {backups.isPending ? (
            <p className="text-sm text-muted-foreground">{t("common.loading")}</p>
          ) : backupList.length === 0 ? (
            <p className="text-[11px] text-muted-foreground">
              {t("detail.worlds.noBackups")}
            </p>
          ) : (
            backupList.map((entry) => (
              <div
                key={entry.fileName}
                className="flex flex-col gap-2 rounded-[18px] bg-card p-3 sm:flex-row sm:items-center"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <p className="truncate text-sm font-medium">{entry.fileName}</p>
                    {entry.automatic ? (
                      <Badge variant="secondary" className="text-[10px]">
                        {t("detail.worlds.automatic")}
                      </Badge>
                    ) : null}
                  </div>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {formatBytes(entry.size)} · {formatDate(entry.modified)}
                  </p>
                </div>
                <div className="flex items-center gap-1.5">
                  <Button
                    variant="outline"
                    size="sm"
                    loading={busy === entry.fileName}
                    onClick={() => setRestoreTarget(entry)}
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                    {t("detail.worlds.restore")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="text-muted-foreground hover:text-destructive"
                    onClick={() => setBackupDeleteTarget(entry)}
                  >
                    <Trash2 className="h-4 w-4" />
                  </Button>
                </div>
              </div>
            ))
          )}
        </CardContent>
      </Card>

      <ConfirmDialog
        open={!!deleteTarget}
        onOpenChange={(openState) => !openState && setDeleteTarget(null)}
        title={t("detail.worlds.deleteConfirm")}
        description={t("detail.worlds.deleteDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy === deleteTarget?.folder}
        onConfirm={() => void remove()}
      />
      <ConfirmDialog
        open={!!restoreTarget}
        onOpenChange={(openState) => !openState && setRestoreTarget(null)}
        title={t("detail.worlds.restoreConfirm")}
        description={t("detail.worlds.restoreDesc")}
        confirmLabel={t("detail.worlds.restore")}
        cancelLabel={t("common.cancel")}
        loading={busy === restoreTarget?.fileName}
        onConfirm={() => void restore()}
      />
      <ConfirmDialog
        open={!!backupDeleteTarget}
        onOpenChange={(openState) => !openState && setBackupDeleteTarget(null)}
        title={t("detail.worlds.deleteBackupConfirm")}
        description={t("detail.worlds.deleteBackupDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy === backupDeleteTarget?.fileName}
        onConfirm={() => void removeBackup()}
      />
    </div>
  );
}

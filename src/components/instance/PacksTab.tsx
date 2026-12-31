import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FileArchive, Info, Plus, Search, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { EmptyState } from "@/components/common/EmptyState";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { api, isTauri } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatBytes } from "@/lib/format";
import type { Instance, PackEntry } from "@/types";

const TITLE_KEYS: Record<string, string> = {
  resourcepack: "detail.tab.resourcepacks",
  shader: "detail.tab.shaders",
  datapack: "detail.tab.datapacks",
};

export function PacksTab({
  instance,
  kind,
}: {
  instance: Instance;
  kind: "resourcepack" | "shader" | "datapack";
}) {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<PackEntry | null>(null);

  const packs = useQuery({
    queryKey: ["packs", instance.id, kind],
    queryFn: () => api.listPacks(instance.id, kind),
  });

  const filtered = useMemo(() => {
    const needle = search.trim().toLowerCase();
    const list = packs.data ?? [];
    if (!needle) return list;
    return list.filter(
      (pack) =>
        pack.title.toLowerCase().includes(needle) ||
        pack.fileName.toLowerCase().includes(needle),
    );
  }, [packs.data, search]);

  async function addFiles() {
    if (!isTauri()) return;
    try {
      const picked = await open({
        multiple: true,
        directory: false,
        filters: [{ name: "Archives", extensions: ["zip"] }],
      });
      const files = Array.isArray(picked) ? picked : picked ? [picked] : [];
      if (files.length === 0) return;
      setBusy(true);
      const added = await api.addPacks(instance.id, kind, files);
      await packs.refetch();
      toast.success(`${t("common.success")}: ${added.length}`);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function toggle(pack: PackEntry, enabled: boolean) {
    try {
      await api.togglePack(instance.id, kind, pack.fileName, enabled);
      await packs.refetch();
    } catch (error) {
      toastError(t, error);
    }
  }

  async function remove() {
    if (!deleteTarget) return;
    setBusy(true);
    try {
      await api.deletePack(instance.id, kind, deleteTarget.fileName);
      await packs.refetch();
      setDeleteTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-4">
      {kind === "shader" ? (
        <Card className="border-primary/20 bg-primary/[0.03]">
          <CardContent className="flex items-start gap-2 p-3 text-xs text-muted-foreground">
            <Info className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
            {t("detail.shaders.hint")}
          </CardContent>
        </Card>
      ) : null}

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
        <Button variant="outline" size="sm" onClick={() => void addFiles()} loading={busy}>
          <Plus className="h-4 w-4" />
          {t("detail.packs.add")}
        </Button>
      </div>

      {packs.isPending ? (
        <p className="text-sm text-muted-foreground">{t("common.loading")}</p>
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={FileArchive}
          title={TITLE_KEYS[kind] ? t(TITLE_KEYS[kind]) : t("detail.packs.empty")}
          description={t("detail.packs.emptyDesc")}
          action={
            <Button variant="outline" onClick={() => void addFiles()}>
              <Plus className="h-4 w-4" />
              {t("detail.packs.add")}
            </Button>
          }
        />
      ) : (
        <div className="space-y-2">
          {filtered.map((pack) => (
            <div
              key={pack.fileName}
              className="flex items-center gap-3 rounded-[20px] bg-card p-3"
            >
              <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-muted">
                <FileArchive className="h-4 w-4 text-muted-foreground" />
              </div>
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{pack.title}</p>
                <p className="truncate text-[11px] text-muted-foreground">
                  {pack.fileName} · {pack.isDir ? t("common.folder") : formatBytes(pack.size)}
                </p>
              </div>
              {!pack.enabled ? (
                <Badge variant="secondary" className="text-[10px]">
                  {t("common.disabled")}
                </Badge>
              ) : null}
              <Switch
                checked={pack.enabled}
                onCheckedChange={(checked) => void toggle(pack, checked)}
              />
              <Button
                variant="ghost"
                size="icon-sm"
                className="text-muted-foreground hover:text-destructive"
                onClick={() => setDeleteTarget(pack)}
              >
                <Trash2 className="h-4 w-4" />
              </Button>
            </div>
          ))}
        </div>
      )}

      <ConfirmDialog
        open={!!deleteTarget}
        onOpenChange={(openState) => !openState && setDeleteTarget(null)}
        title={t("detail.packs.deleteConfirm")}
        description={t("detail.packs.deleteDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={busy}
        onConfirm={() => void remove()}
      />
    </div>
  );
}

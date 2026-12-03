import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { Download, Loader2, RefreshCw, Search } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { EmptyState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { loaderLabel } from "@/lib/format";
import { useAppStore } from "@/stores/app";

interface ImportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

function sourceKey(source: string) {
  if (source === "official") return "import.source.minecraft";
  return `import.source.${source}`;
}

export function ImportDialog({ open, onOpenChange }: ImportDialogProps) {
  const { t } = useTranslation();
  const patchInstance = useAppStore((state) => state.patchInstance);
  const refreshInstances = useAppStore((state) => state.refreshInstances);
  const [importing, setImporting] = useState<string | null>(null);
  const [imported, setImported] = useState<string[]>([]);

  const query = useQuery({
    queryKey: ["import-candidates"],
    queryFn: api.scanOtherLaunchers,
    enabled: open,
    staleTime: 0,
  });

  useEffect(() => {
    if (!open) {
      setImported([]);
      return;
    }
    void query.refetch();
  }, [open]);

  async function importOne(id: string) {
    setImporting(id);
    try {
      const instance = await api.importOtherInstance(id);
      patchInstance(instance);
      await refreshInstances();
      setImported((current) => [...current, id]);
      toast.success(t("instances.imported"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setImporting(null);
    }
  }

  const candidates = query.data ?? [];

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[88vh] max-w-2xl overflow-hidden">
        <DialogHeader>
          <DialogTitle>{t("instances.importTitle")}</DialogTitle>
          <DialogDescription>{t("instances.importDesc")}</DialogDescription>
        </DialogHeader>

        <div className="flex items-center justify-between">
          <p className="text-xs text-muted-foreground">
            {query.isFetching
              ? t("instances.scanning")
              : `${candidates.length} ${t("browse.total").toLowerCase()}`}
          </p>
          <Button
            variant="outline"
            size="sm"
            onClick={() => void query.refetch()}
            disabled={query.isFetching}
          >
            {query.isFetching ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <RefreshCw className="h-3.5 w-3.5" />
            )}
            {t("instances.scan")}
          </Button>
        </div>

        <div className="max-h-[52vh] space-y-2 overflow-y-auto pr-1 scrollbar-thin">
          {query.isPending ? (
            <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted-foreground">
              <Loader2 className="h-4 w-4 animate-spin" />
              {t("instances.scanning")}
            </div>
          ) : candidates.length === 0 ? (
            <EmptyState
              icon={Search}
              title={t("instances.noCandidates")}
              description={t("import.emptyDesc")}
              compact
            />
          ) : (
            candidates.map((candidate) => {
              const done = imported.includes(candidate.id);
              return (
                <div
                  key={candidate.id}
                  className="flex items-center gap-3 rounded-2xl bg-surface-low p-3"
                >
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
                    <Download className="h-4 w-4" />
                  </div>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{candidate.name}</p>
                    <div className="mt-0.5 flex flex-wrap items-center gap-1 text-[11px] text-muted-foreground">
                      <Badge variant="outline" className="px-1.5 py-0 text-[10px]">
                        {t(sourceKey(candidate.source), {
                          defaultValue: candidate.source,
                        })}
                      </Badge>
                      {candidate.gameVersion ? <span>{candidate.gameVersion}</span> : null}
                      {candidate.loader ? (
                        <span>· {loaderLabel(candidate.loader)}</span>
                      ) : null}
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant={done ? "outline" : "default"}
                    disabled={done || importing !== null}
                    loading={importing === candidate.id}
                    onClick={() => void importOne(candidate.id)}
                  >
                    {done ? t("import.imported") : t("import.button")}
                  </Button>
                </div>
              );
            })
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t("common.close")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

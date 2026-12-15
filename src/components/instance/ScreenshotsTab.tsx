import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import {
  Camera,
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  FolderOpen,
} from "lucide-react";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { EmptyState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatDate } from "@/lib/format";
import { useImageSrc } from "@/lib/useImage";
import { useRetainedValue } from "@/lib/useRetainedValue";
import type { FileEntry, Instance } from "@/types";

function ScreenshotCard({
  file,
  onOpen,
}: {
  file: FileEntry;
  onOpen: (file: FileEntry) => void;
}) {
  const src = useImageSrc(file.path);
  return (
    <button
      type="button"
      className="group relative aspect-video overflow-hidden rounded-lg border border-border/70 bg-muted text-left"
      onClick={() => src && onOpen(file)}
    >
      {src ? (
        <img
          src={src}
          alt={file.name}
          className="h-full w-full object-cover transition-transform duration-300 ease-out group-hover:scale-[1.02]"
        />
      ) : (
        <div className="flex h-full items-center justify-center">
          <Camera className="h-6 w-6 text-muted-foreground" />
        </div>
      )}
      <div className="absolute inset-x-0 bottom-0 bg-slate-950/55 px-2 py-1.5 opacity-0 transition-opacity duration-300 ease-out group-hover:opacity-100">
        <p className="truncate text-[11px] text-white">{file.name}</p>
      </div>
    </button>
  );
}

export function ScreenshotsTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const [index, setIndex] = useState<number | null>(null);

  const screenshots = useQuery({
    queryKey: ["screenshots", instance.id],
    queryFn: () => api.listScreenshots(instance.id),
  });

  const list = screenshots.data ?? [];
  const selected = index !== null ? (list[index] ?? null) : null;
  const shown = useRetainedValue(selected);
  const shownIndex = shown ? list.findIndex((item) => item.path === shown.path) : -1;
  const selectedSrc = useImageSrc(shown?.path);

  function move(delta: number) {
    if (index === null || list.length === 0) return;
    setIndex((index + delta + list.length) % list.length);
  }

  if (screenshots.isPending) {
    return <p className="text-sm text-muted-foreground">{t("common.loading")}</p>;
  }

  if (list.length === 0) {
    return (
      <EmptyState
        icon={Camera}
        title={t("detail.screenshots.empty")}
        description={t("detail.screenshots.emptyDesc")}
      />
    );
  }

  return (
    <>
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {list.map((file) => (
          <ScreenshotCard
            key={file.path}
            file={file}
            onOpen={(target) =>
              setIndex(list.findIndex((item) => item.path === target.path))
            }
          />
        ))}
      </div>

      <Dialog open={!!selected} onOpenChange={(open) => !open && setIndex(null)}>
        <DialogContent
          className="max-w-4xl p-3"
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft") move(-1);
            if (event.key === "ArrowRight") move(1);
          }}
        >
          <DialogTitle className="sr-only">{shown?.name ?? t("detail.tab.screenshots")}</DialogTitle>
          {shown ? (
            <>
              <div className="relative">
                {selectedSrc ? (
                  <img
                    src={selectedSrc}
                    alt={shown.name}
                    className="max-h-[74vh] w-full rounded-lg bg-muted object-contain"
                  />
                ) : (
                  <div className="flex h-64 items-center justify-center rounded-lg bg-muted">
                    <Camera className="h-8 w-8 text-muted-foreground" />
                  </div>
                )}
                {list.length > 1 ? (
                  <>
                    <Button
                      variant="secondary"
                      size="icon-sm"
                      className="absolute left-2 top-1/2 -translate-y-1/2 shadow-md"
                      onClick={() => move(-1)}
                      aria-label={t("common.back")}
                    >
                      <ChevronLeft className="h-4 w-4" />
                    </Button>
                    <Button
                      variant="secondary"
                      size="icon-sm"
                      className="absolute right-2 top-1/2 -translate-y-1/2 shadow-md"
                      onClick={() => move(1)}
                      aria-label={t("common.next")}
                    >
                      <ChevronRight className="h-4 w-4" />
                    </Button>
                  </>
                ) : null}
              </div>
              <div className="flex items-center justify-between gap-2 px-1">
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium">{shown.name}</p>
                  <p className="text-[11px] text-muted-foreground">
                    {formatDate(shown.modified)}
                    {list.length > 1 && shownIndex >= 0
                      ? ` · ${shownIndex + 1} / ${list.length}`
                      : ""}
                  </p>
                </div>
                <div className="flex shrink-0 gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() =>
                      void api
                        .revealPath(shown.path)
                        .catch((error) => toastError(t, error))
                    }
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    {t("common.showInFolder")}
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() =>
                      void api
                        .openPath(shown.path)
                        .catch((error) => toastError(t, error))
                    }
                  >
                    <ExternalLink className="h-3.5 w-3.5" />
                    {t("common.open")}
                  </Button>
                </div>
              </div>
            </>
          ) : null}
        </DialogContent>
      </Dialog>
    </>
  );
}

import { useTranslation } from "react-i18next";
import {
  CheckCircle2,
  Download,
  Loader2,
  X,
  XCircle,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { api } from "@/lib/api";
import {
  localizeFinishedMessage,
  localizeJobLabel,
  localizeTask,
} from "@/lib/backendText";
import { toastError } from "@/lib/errors";
import { formatBytes, formatSpeed } from "@/lib/format";
import { cn } from "@/lib/utils";
import { activeJobList, useDownloadsStore } from "@/stores/downloads";

function jobPercent(done: number, total: number, filesDone: number, filesTotal: number) {
  if (filesTotal > 0 && filesDone >= filesTotal) return 100;
  if (total > 0 && done >= total) return 100;
  const bytes = total > 0 ? (done / total) * 100 : 0;
  const files = filesTotal > 0 ? (filesDone / filesTotal) * 100 : 0;
  return Math.min(100, Math.round(Math.max(bytes, files)));
}

export function DownloadsPanel() {
  const { t } = useTranslation();
  const open = useDownloadsStore((state) => state.open);
  const setOpen = useDownloadsStore((state) => state.setOpen);
  const jobsMap = useDownloadsStore((state) => state.jobs);
  const tasksMap = useDownloadsStore((state) => state.tasks);
  const finished = useDownloadsStore((state) => state.finished);
  const clearFinished = useDownloadsStore((state) => state.clearFinished);
  const cancelJobLocal = useDownloadsStore((state) => state.cancelJobLocal);

  const jobs = activeJobList(jobsMap);
  const tasks = Object.values(tasksMap);

  async function cancel(jobId: string) {
    try {
      await api.cancelDownload(jobId);
      cancelJobLocal(jobId);
      toast.message(t("downloads.cancelled"));
    } catch (error) {
      toastError(t, error);
    }
  }

  async function cancelAll() {
    try {
      await api.cancelDownloads();
      jobs.forEach((job) => cancelJobLocal(job.jobId));
    } catch (error) {
      toastError(t, error);
    }
  }

  return (
    <>
      {open ? (
        <div
          className="fixed inset-0 z-30 bg-transparent"
          onClick={() => setOpen(false)}
          aria-hidden
        />
      ) : null}
      <aside
        className={cn(
          "md3-side-panel fixed bottom-3 right-3 top-3 z-40 flex w-[392px] max-w-[94vw] flex-col rounded-[28px] bg-surface-low shadow-2xl",
          open
            ? "translate-x-0 opacity-100"
            : "pointer-events-none translate-x-[112%] opacity-0",
        )}
        aria-hidden={!open}
      >
        <div className="flex h-16 items-center justify-between px-5">
          <div className="flex items-center gap-2.5">
            <span className="flex h-9 w-9 items-center justify-center rounded-full bg-primary-container text-primary-on-container">
              <Download className="h-4 w-4" />
            </span>
            <p className="text-lg font-extrabold">{t("downloads.title")}</p>
            {jobs.length + tasks.length > 0 ? (
              <span className="rounded-full bg-primary-container px-2.5 py-0.5 text-[11px] font-extrabold text-primary-on-container">
                {jobs.length + tasks.length}
              </span>
            ) : null}
          </div>
          <div className="flex items-center gap-1">
            {jobs.length > 0 ? (
              <Button variant="ghost" size="sm" onClick={() => void cancelAll()}>
                {t("downloads.cancelAll")}
              </Button>
            ) : null}
            <Button variant="ghost" size="icon-sm" onClick={() => setOpen(false)}>
              <X className="h-4 w-4" />
            </Button>
          </div>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto px-4 pb-4 pt-1 scrollbar-thin">
          <section className="space-y-2">
            <p className="px-1 text-[11px] font-extrabold uppercase tracking-wide text-muted-foreground">
              {t("downloads.active")}
            </p>
            {jobs.length === 0 && tasks.length === 0 ? (
              <div className="rounded-[24px] border border-dashed border-outline-variant px-4 py-8 text-center">
                <p className="text-sm font-bold">{t("downloads.empty")}</p>
                <p className="mt-1 text-xs font-medium text-muted-foreground">
                  {t("downloads.emptyDesc")}
                </p>
              </div>
            ) : null}

            {jobs.map((job) => {
              const percent = jobPercent(
                job.bytesDone,
                job.bytesTotal,
                job.completedFiles,
                job.totalFiles,
              );
              return (
                <div
                  key={job.jobId}
                  className="rounded-[24px] bg-card p-4"
                >
                  <div className="flex items-start justify-between gap-2">
                    <p className="min-w-0 flex-1 truncate text-sm font-bold">
                      {localizeJobLabel(t, job.label)}
                    </p>
                    <button
                      type="button"
                      className="rounded-full p-1 text-muted-foreground transition-colors hover:bg-destructive/10 hover:text-destructive"
                      onClick={() => void cancel(job.jobId)}
                      title={t("downloads.cancel")}
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                  <Progress value={percent} className="mt-3" />
                  <div className="mt-2 flex items-center justify-between gap-2 text-[11px] font-medium text-muted-foreground">
                    <span className="truncate">
                      {job.completedFiles}/{job.totalFiles} {t("downloads.files")}
                      {job.bytesTotal > 0
                        ? ` · ${formatBytes(job.bytesDone)} / ${formatBytes(job.bytesTotal)}`
                        : ""}
                    </span>
                    <span className="shrink-0">
                      {job.speedBps > 0 ? formatSpeed(job.speedBps) : `${percent}%`}
                    </span>
                  </div>
                  {job.current.length > 0 ? (
                    <p className="mt-1 truncate text-[11px] font-medium text-muted-foreground/80">
                      {job.current[0]}
                    </p>
                  ) : null}
                </div>
              );
            })}

            {tasks.map((rawTask) => {
              const task = localizeTask(t, rawTask);
              return (
                <div
                  key={task.id}
                  className="rounded-[24px] bg-card p-4"
                >
                  <div className="flex items-center gap-2">
                    <Loader2 className="h-3.5 w-3.5 animate-spin text-primary" />
                    <p className="min-w-0 flex-1 truncate text-sm font-bold">
                      {task.title}
                    </p>
                    <span className="text-[11px] font-semibold text-muted-foreground">
                      {Math.round(task.progress * 100)}%
                    </span>
                  </div>
                  <Progress value={Math.round(task.progress * 100)} className="mt-3" />
                  {task.message ? (
                    <p className="mt-2 truncate text-[11px] font-medium text-muted-foreground">
                      {task.message}
                    </p>
                  ) : null}
                </div>
              );
            })}
          </section>

          <section className="space-y-2">
            <div className="flex items-center justify-between px-1">
              <p className="text-[11px] font-extrabold uppercase tracking-wide text-muted-foreground">
                {t("downloads.finished")}
              </p>
              {finished.length > 0 ? (
                <button
                  type="button"
                  className="text-[11px] font-semibold text-muted-foreground transition-colors hover:text-foreground"
                  onClick={clearFinished}
                >
                  {t("downloads.clearFinished")}
                </button>
              ) : null}
            </div>
            {finished.length === 0 ? (
              <p className="px-1 text-xs font-medium text-muted-foreground">
                {t("downloads.empty")}
              </p>
            ) : (
              finished.map((item) => (
                <div
                  key={`${item.jobId}-${item.at}`}
                  className="flex items-start gap-2.5 rounded-[20px] bg-card/70 px-3.5 py-3"
                >
                  {item.success ? (
                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-600 dark:text-emerald-400" />
                  ) : item.cancelled ? (
                    <XCircle className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
                  ) : (
                    <XCircle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-semibold">
                      {localizeJobLabel(t, item.label)}
                    </p>
                    <p className="truncate text-[11px] font-medium text-muted-foreground">
                      {item.cancelled
                        ? t("downloads.cancelled")
                        : item.success
                          ? t("downloads.done")
                          : localizeFinishedMessage(t, item.message) ||
                            t("downloads.failed")}
                    </p>
                  </div>
                </div>
              ))
            )}
          </section>
        </div>
      </aside>
    </>
  );
}

import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import {
  Copy,
  FolderOpen,
  RefreshCw,
  ScrollText,
  Search,
  Trash2,
  Upload,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { EmptyState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { copyText } from "@/lib/clipboard";
import { formatBytes, formatDate } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useGameStore } from "@/stores/game";
import type { FileEntry, Instance } from "@/types";

const LIVE = "__live__";

const EMPTY_LINES: string[] = [];

function lineClass(line: string) {
  if (/\b(ERROR|SEVERE|FATAL)\b/i.test(line)) return "log-error";
  if (/\bWARN(ING)?\b/i.test(line)) return "log-warn";
  if (/\b(DEBUG|TRACE)\b/i.test(line)) return "log-debug";
  return "log-info";
}

function levelOf(line: string) {
  if (/\b(ERROR|SEVERE|FATAL)\b/i.test(line)) return "error";
  if (/\bWARN(ING)?\b/i.test(line)) return "warn";
  if (/\b(DEBUG|TRACE)\b/i.test(line)) return "debug";
  return "info";
}

export function LogsTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const running = useGameStore((state) => state.running);
  const runningId = useGameStore((state) => state.instanceId);
  const liveLines = useGameStore((state) => state.logs[instance.id]) ?? EMPTY_LINES;
  const clearLogs = useGameStore((state) => state.clearLogs);

  const [selected, setSelected] = useState<string>(LIVE);
  const [search, setSearch] = useState("");
  const [level, setLevel] = useState("all");
  const [busy, setBusy] = useState(false);
  const [hiddenLogs, setHiddenLogs] = useState<Set<string>>(() => new Set());
  const deleteTimers = useRef<Map<string, number>>(new Map());
  const scrollRef = useRef<HTMLDivElement | null>(null);

  const isLive = running && runningId === instance.id;
  const logs = useQuery({
    queryKey: ["logs", instance.id],
    queryFn: () => api.listLogs(instance.id),
  });

  const files = useMemo(
    () => (logs.data ?? []).filter((file) => !hiddenLogs.has(file.path)),
    [logs.data, hiddenLogs],
  );

  const logFile = useQuery({
    queryKey: ["log", instance.id, selected],
    queryFn: () => api.readLog(instance.id, selected),
    enabled: selected !== LIVE,
  });

  useEffect(() => {
    if (!logs.data || logs.data.length === 0) return;
    if (selected === LIVE) {
      if (!isLive) setSelected(logs.data[0].path);
      return;
    }
    if (!logs.data.some((file) => file.path === selected)) {
      setSelected(isLive ? LIVE : logs.data[0].path);
    }
  }, [logs.data, isLive]);

  const rawLines = useMemo(() => {
    const text = selected === LIVE ? liveLines.join("\n") : (logFile.data ?? "");
    if (!text) return [];
    return text.split(/\r?\n/);
  }, [selected, liveLines, logFile.data]);

  const visibleLines = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return rawLines.filter((line) => {
      if (needle && !line.toLowerCase().includes(needle)) return false;
      if (level !== "all" && levelOf(line) !== level) return false;
      return true;
    });
  }, [rawLines, search, level]);

  useEffect(() => {
    if (selected !== LIVE) return;
    const node = scrollRef.current;
    if (node) node.scrollTop = node.scrollHeight;
  }, [visibleLines, selected]);

  async function copyAll() {
    const text = visibleLines.join("\n");
    if (!text) return;
    const ok = await copyText(text);
    if (ok) toast.success(t("common.copied"));
    else toast.error(t("errors.generic"));
  }

  async function upload() {
    if (selected === LIVE) return;
    setBusy(true);
    try {
      const url = await api.uploadLog(instance.id, selected);
      const ok = await copyText(url);
      toast.success(
        ok ? `${t("detail.uploaded")}: ${url}` : url,
        { duration: 8000 },
      );
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  function requestDelete(file: FileEntry) {
    setHiddenLogs((prev) => new Set(prev).add(file.path));
    if (selected === file.path) setSelected(LIVE);
    let undone = false;
    const timer = window.setTimeout(() => {
      deleteTimers.current.delete(file.path);
      if (undone) return;
      void finalizeDelete(file);
    }, 8000);
    deleteTimers.current.set(file.path, timer);

    toast(t("common.deleted"), {
      description: file.name,
      duration: 8000,
      action: {
        label: t("common.undo"),
        onClick: () => {
          undone = true;
          const pending = deleteTimers.current.get(file.path);
          if (pending) window.clearTimeout(pending);
          deleteTimers.current.delete(file.path);
          setHiddenLogs((prev) => {
            const next = new Set(prev);
            next.delete(file.path);
            return next;
          });
          toast.success(t("common.restored"));
        },
      },
    });
  }

  async function finalizeDelete(file: FileEntry) {
    try {
      await api.deleteLog(instance.id, file.path);
      await logs.refetch();
    } catch (error) {
      setHiddenLogs((prev) => {
        const next = new Set(prev);
        next.delete(file.path);
        return next;
      });
      toastError(t, error);
    }
  }

  return (
    <div className="grid gap-4 lg:grid-cols-[260px_1fr]">
      <div className="space-y-2">
        {isLive ? (
          <button
            type="button"
            onClick={() => setSelected(LIVE)}
            className={cn(
              "flex w-full items-center gap-2 rounded-[20px] px-3 py-2.5 text-left text-sm transition-colors",
              selected === LIVE
                ? "bg-secondary text-secondary-foreground"
                : "bg-card text-foreground hover:bg-surface-high",
            )}
          >
            <span className="relative flex h-2 w-2">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-primary/60" />
              <span className="relative inline-flex h-2 w-2 rounded-full bg-primary" />
            </span>
            <span className="truncate font-bold">{t("detail.liveLog")}</span>
            <Badge variant="secondary" className="ml-auto text-[10px]">
              {liveLines.length}
            </Badge>
          </button>
        ) : null}

        {logs.isPending ? (
          <p className="px-1 text-xs text-muted-foreground">{t("common.loading")}</p>
        ) : files.length === 0 ? (
          <p className="px-1 text-xs text-muted-foreground">{t("detail.noLogs")}</p>
        ) : (
          files.map((file) => (
            <button
              key={file.path}
              type="button"
              onClick={() => setSelected(file.path)}
              className={cn(
                "flex w-full items-start gap-2 rounded-[20px] px-3 py-2.5 text-left transition-colors",
                selected === file.path
                  ? "bg-secondary text-secondary-foreground"
                  : "bg-card text-foreground hover:bg-surface-high",
              )}
            >
              <ScrollText className="mt-0.5 h-3.5 w-3.5 shrink-0 opacity-70" />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-xs font-bold">{file.name}</span>
                <span className="block text-[10px] font-medium opacity-70">
                  {formatBytes(file.size)} · {formatDate(file.modified)}
                </span>
              </span>
            </button>
          ))
        )}
      </div>

      <Card className="min-w-0 overflow-hidden">
        <div className="flex flex-col gap-2 border-b border-outline-variant/60 p-4 sm:flex-row sm:items-center">
          <div className="relative flex-1">
            <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder={t("detail.searchLog")}
              className="h-10 pl-11 text-sm"
            />
          </div>
          <div className="flex items-center gap-1.5">
            <Select value={level} onValueChange={setLevel}>
              <SelectTrigger className="h-10 w-32 text-[13px]">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="all">{t("common.all")}</SelectItem>
                <SelectItem value="error">ERROR</SelectItem>
                <SelectItem value="warn">WARN</SelectItem>
                <SelectItem value="info">INFO</SelectItem>
                <SelectItem value="debug">DEBUG</SelectItem>
              </SelectContent>
            </Select>
            <Button variant="outline" size="icon-sm" onClick={() => void copyAll()} title={t("detail.copyLog")}>
              <Copy className="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="outline"
              size="icon-sm"
              onClick={() => void logs.refetch()}
              title={t("common.refresh")}
            >
              <RefreshCw className={cn("h-3.5 w-3.5", logs.isFetching && "animate-spin")} />
            </Button>
            <Button
              variant="outline"
              size="icon-sm"
              onClick={() =>
                void api
                  .openInstanceFolder(instance.id)
                  .catch((error) => toastError(t, error))
              }
              title={t("common.openFolder")}
            >
              <FolderOpen className="h-3.5 w-3.5" />
            </Button>
            {selected === LIVE ? (
              <Button
                variant="outline"
                size="icon-sm"
                onClick={() => clearLogs(instance.id)}
                title={t("detail.clearLog")}
              >
                <Trash2 className="h-3.5 w-3.5" />
              </Button>
            ) : (
              <>
                <Button
                  variant="outline"
                  size="icon-sm"
                  onClick={() => void upload()}
                  loading={busy}
                  title={t("detail.uploadLog")}
                >
                  <Upload className="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="outline"
                  size="icon-sm"
                  onClick={() => {
                    const file = logs.data?.find((item) => item.path === selected);
                    if (file) requestDelete(file);
                  }}
                  title={t("common.delete")}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </>
            )}
          </div>
        </div>

        <CardContent className="p-0">
          {selected !== LIVE && logFile.isPending ? (
            <p className="p-4 text-xs text-muted-foreground">{t("common.loading")}</p>
          ) : visibleLines.length === 0 ? (
            <EmptyState
              icon={ScrollText}
              title={selected === LIVE ? t("detail.liveLog") : t("detail.logEmpty")}
              description={
                selected === LIVE ? t("detail.noLogs") : t("detail.selectLog")
              }
              compact
              className="border-0"
            />
          ) : (
            <div
              ref={scrollRef}
              className="max-h-[58vh] overflow-auto p-3 scrollbar-thin"
            >
              {visibleLines.map((line, index) => (
                <div key={index} className={cn("log-line", lineClass(line))}>
                  {line || "\u00A0"}
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

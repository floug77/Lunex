import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  EyeOff,
  Image as ImageIcon,
  Loader2,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Server,
  Trash2,
  Users,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { EmptyState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { localizeServerError } from "@/lib/backendText";
import { toastError } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { useRetainedValue } from "@/lib/useRetainedValue";
import type { Instance, ServerEntry, ServerStatus } from "@/types";

function serverIcon(icon: string | null) {
  if (!icon) return null;
  if (icon.startsWith("data:")) return icon;
  return `data:image/png;base64,${icon}`;
}

const EMPTY: ServerEntry = {
  name: "",
  ip: "",
  icon: null,
  acceptTextures: true,
  hidden: false,
};

type PingState = ServerStatus | "loading";

export function ServersTab({ instance }: { instance: Instance }) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState<{ index: number | null; server: ServerEntry } | null>(
    null,
  );
  const shownEditing = useRetainedValue(editing);
  const [busy, setBusy] = useState(false);
  const [pingingAll, setPingingAll] = useState(false);
  const [statuses, setStatuses] = useState<Record<string, PingState>>({});
  const autoPinged = useRef<Set<string>>(new Set());

  const servers = useQuery({
    queryKey: ["servers", instance.id],
    queryFn: () => api.listServers(instance.id),
  });

  async function ping(address: string) {
    if (!address.trim()) return;
    setStatuses((prev) => ({ ...prev, [address]: "loading" }));
    try {
      const status = await api.pingServer(address);
      setStatuses((prev) => ({ ...prev, [address]: status }));
    } catch (error) {
      setStatuses((prev) => {
        const next = { ...prev };
        delete next[address];
        return next;
      });
      toastError(t, error);
    }
  }

  useEffect(() => {
    if (!servers.data) return;
    for (const server of servers.data) {
      const address = server.ip.trim();
      if (!address || autoPinged.current.has(address)) continue;
      autoPinged.current.add(address);
      void ping(address);
    }
  }, [servers.data]);

  async function pingAll() {
    const addresses = [
      ...new Set((servers.data ?? []).map((server) => server.ip.trim()).filter(Boolean)),
    ];
    if (addresses.length === 0) return;
    setPingingAll(true);
    await Promise.all(addresses.map((address) => ping(address)));
    setPingingAll(false);
  }

  async function save() {
    if (!editing) return;
    const server = editing.server;
    if (!server.ip.trim()) return;
    setBusy(true);
    try {
      await api.upsertServer(
        instance.id,
        { ...server, name: server.name.trim(), ip: server.ip.trim() },
        editing.index ?? undefined,
      );
      await servers.refetch();
      setEditing(null);
      toast.success(t("detail.servers.saved"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function remove(index: number) {
    setBusy(true);
    try {
      await api.deleteServer(instance.id, index);
      await servers.refetch();
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  async function join(index: number) {
    setBusy(true);
    try {
      await api.quickJoin(instance.id, index);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  const list = servers.data ?? [];

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-sm text-muted-foreground">
          {list.length > 0 ? `${list.length}` : t("detail.servers.empty")}
        </p>
        <div className="flex items-center gap-2">
          {list.length > 0 ? (
            <Button
              variant="outline"
              size="sm"
              loading={pingingAll}
              onClick={() => void pingAll()}
            >
              <Activity className="h-4 w-4" />
              {t("detail.servers.pingAll")}
            </Button>
          ) : null}
          <Button
            size="sm"
            onClick={() => setEditing({ index: null, server: { ...EMPTY } })}
          >
            <Plus className="h-4 w-4" />
            {t("detail.servers.add")}
          </Button>
        </div>
      </div>

      {servers.isPending ? (
        <p className="text-sm text-muted-foreground">{t("common.loading")}</p>
      ) : list.length === 0 ? (
        <EmptyState
          icon={Server}
          title={t("detail.servers.empty")}
          description={t("detail.servers.emptyDesc")}
          action={
            <Button
              variant="outline"
              onClick={() => setEditing({ index: null, server: { ...EMPTY } })}
            >
              <Plus className="h-4 w-4" />
              {t("detail.servers.add")}
            </Button>
          }
        />
      ) : (
        <div className="space-y-2">
          {list.map((server, index) => {
            const state = statuses[server.ip];
            const loading = state === "loading";
            const status = state && state !== "loading" ? state : null;
            const icon =
              serverIcon(server.icon) ?? serverIcon(status?.favicon ?? null);
            return (
              <div
                key={`${server.ip}-${index}`}
                className="flex items-start gap-3 rounded-[20px] bg-card p-3"
              >
                <div className="relative flex h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-muted">
                  {icon ? (
                    <img src={icon} alt="" className="h-full w-full object-cover" />
                  ) : (
                    <ImageIcon className="h-4 w-4 text-muted-foreground" />
                  )}
                  {status ? (
                    <span
                      className={cn(
                        "absolute bottom-0 right-0 h-2.5 w-2.5 rounded-full ring-2 ring-card",
                        status.online ? "bg-emerald-500" : "bg-destructive",
                      )}
                      title={
                        status.online
                          ? t("detail.servers.onlineNow")
                          : t("detail.servers.offline")
                      }
                    />
                  ) : null}
                </div>

                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <p className="truncate text-sm font-medium">
                      {server.name || server.ip}
                    </p>
                    {server.hidden ? (
                      <Badge variant="outline" className="gap-0.5 text-[10px]">
                        <EyeOff className="h-2.5 w-2.5" />
                        {t("detail.servers.hidden")}
                      </Badge>
                    ) : null}
                    {loading ? (
                      <Badge variant="secondary" className="gap-1 text-[10px]">
                        <Loader2 className="h-2.5 w-2.5 animate-spin" />
                        {t("detail.servers.pinging")}
                      </Badge>
                    ) : status?.online ? (
                      <>
                        <Badge variant="secondary" className="gap-1 text-[10px]">
                          <Users className="h-2.5 w-2.5" />
                          {t("detail.servers.players", {
                            online: status.playersOnline,
                            max: status.playersMax,
                          })}
                        </Badge>
                        {status.latencyMs != null ? (
                          <Badge variant="outline" className="text-[10px]">
                            {t("detail.servers.latency", { ms: status.latencyMs })}
                          </Badge>
                        ) : null}
                        {status.version ? (
                          <Badge variant="outline" className="text-[10px]">
                            {status.version}
                          </Badge>
                        ) : null}
                      </>
                    ) : status ? (
                      <Badge
                        variant="outline"
                        className="border-destructive/40 text-[10px] text-destructive"
                      >
                        {t("detail.servers.offline")}
                      </Badge>
                    ) : null}
                  </div>
                  <p className="truncate text-[11px] text-muted-foreground">
                    {server.ip}
                  </p>
                  {status?.online && status.motd ? (
                    <p className="truncate text-[11px] text-muted-foreground">
                      {status.motd}
                    </p>
                  ) : status && !status.online ? (
                    <p className="truncate text-[11px] text-muted-foreground">
                      {status.error
                        ? localizeServerError(t, status.error)
                        : t("detail.servers.pingFailed")}
                    </p>
                  ) : null}
                </div>

                <div className="flex shrink-0 items-center gap-1">
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title={t("detail.servers.ping")}
                    onClick={() => void ping(server.ip)}
                  >
                    {loading ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <RefreshCw className="h-3.5 w-3.5" />
                    )}
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => void join(index)}
                    disabled={busy}
                  >
                    <Play className="h-3.5 w-3.5" />
                    <span className="hidden sm:inline">
                      {t("detail.servers.quickJoin")}
                    </span>
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    onClick={() => setEditing({ index, server: { ...server } })}
                  >
                    <Pencil className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="text-muted-foreground hover:text-destructive"
                    onClick={() => void remove(index)}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      <Dialog
        open={!!editing}
        onOpenChange={(openState) => !openState && setEditing(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>
              {shownEditing?.index === null
                ? t("detail.servers.add")
                : t("detail.servers.edit")}
            </DialogTitle>
          </DialogHeader>

          {shownEditing ? (
            <div className="space-y-3">
              <div className="space-y-2">
                <Label htmlFor="server-name">{t("detail.servers.name")}</Label>
                <Input
                  id="server-name"
                  value={shownEditing.server.name}
                  onChange={(event) =>
                    setEditing({
                      ...shownEditing,
                      server: { ...shownEditing.server, name: event.target.value },
                    })
                  }
                />
              </div>
              <div className="space-y-2">
                <Label htmlFor="server-ip">{t("detail.servers.address")}</Label>
                <Input
                  id="server-ip"
                  value={shownEditing.server.ip}
                  placeholder="play.example.com:25565"
                  onChange={(event) =>
                    setEditing({
                      ...shownEditing,
                      server: { ...shownEditing.server, ip: event.target.value },
                    })
                  }
                />
              </div>
              <div className="flex items-center justify-between rounded-2xl bg-surface-low p-3.5">
                <Label className="font-normal">
                  {t("detail.servers.acceptTextures")}
                </Label>
                <Switch
                  checked={shownEditing.server.acceptTextures}
                  onCheckedChange={(checked) =>
                    setEditing({
                      ...shownEditing,
                      server: { ...shownEditing.server, acceptTextures: checked },
                    })
                  }
                />
              </div>
              <div className="flex items-center justify-between rounded-2xl bg-surface-low p-3.5">
                <Label className="font-normal">{t("detail.servers.hidden")}</Label>
                <Switch
                  checked={shownEditing.server.hidden}
                  onCheckedChange={(checked) =>
                    setEditing({
                      ...shownEditing,
                      server: { ...shownEditing.server, hidden: checked },
                    })
                  }
                />
              </div>
            </div>
          ) : null}

          <DialogFooter>
            <Button variant="outline" onClick={() => setEditing(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              loading={busy}
              disabled={!shownEditing?.server.ip.trim()}
              onClick={() => void save()}
            >
              {t("common.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  AlertCircle,
  Check,
  Copy,
  ExternalLink,
  Loader2,
  LogIn,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Separator } from "@/components/ui/separator";
import { api, isTauri } from "@/lib/api";
import { copyText } from "@/lib/clipboard";
import { errorText, toastError } from "@/lib/errors";
import { onEvent } from "@/lib/events";
import { useAppStore } from "@/stores/app";
import type { DeviceCodeInfo } from "@/types";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function MicrosoftLoginDialog({ open, onOpenChange }: Props) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const settings = useAppStore((state) => state.settings);
  const refreshAccounts = useAppStore((state) => state.refreshAccounts);
  const refreshSettings = useAppStore((state) => state.refreshSettings);

  const [info, setInfo] = useState<DeviceCodeInfo | null>(null);
  const [starting, setStarting] = useState(false);
  const [browserBusy, setBrowserBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const clientId = settings?.microsoftClientId?.trim() ?? "";

  useEffect(() => {
    if (!open) return;
    setError(null);
    setInfo(null);
    if (!clientId) {
      setError(t("accounts.clientIdHint"));
      return;
    }
    void start();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    let unlisten: UnlistenFn | undefined;
    let cancelled = false;
    void onEvent("auth:device-result", (event) => {
      if (event.ok) {
        setInfo(null);
        setStarting(false);
        onOpenChange(false);
      } else if (event.message) {
        setError(
          errorText(
            t,
            event.code ? `${event.code}|${event.message}` : event.message,
          ),
        );
      }
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [open, onOpenChange, refreshAccounts, refreshSettings, t]);

  async function start() {
    setStarting(true);
    setError(null);
    try {
      const device = await api.msDeviceStart(clientId || undefined);
      setInfo(device);
    } catch (err) {
      setError(errorText(t, err));
    } finally {
      setStarting(false);
    }
  }

  async function copyCode() {
    if (!info) return;
    const ok = await copyText(info.userCode);
    if (ok) toast.success(t("common.copied"));
  }

  async function openBrowser() {
    if (!info) return;
    try {
      await api.openUrl(info.verificationUri);
    } catch (err) {
      toastError(t, err);
    }
  }

  async function browserLogin() {
    setBrowserBusy(true);
    setError(null);
    try {
      await api.msBrowserLogin(clientId || undefined);
      await refreshAccounts();
      await refreshSettings();
      toast.success(t("accounts.loginSuccess"));
      onOpenChange(false);
    } catch (err) {
      setError(errorText(t, err));
    } finally {
      setBrowserBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>{t("accounts.microsoftTitle")}</DialogTitle>
          <DialogDescription>{t("accounts.microsoftDesc")}</DialogDescription>
        </DialogHeader>

        {!clientId ? (
          <div className="space-y-3 rounded-lg border border-amber-500/30 bg-amber-500/5 p-3">
            <p className="flex items-center gap-2 text-sm font-medium text-amber-700 dark:text-amber-400">
              <AlertCircle className="h-4 w-4" />
              {t("accounts.clientIdMissing")}
            </p>
            <p className="text-xs text-muted-foreground">{t("accounts.clientIdHint")}</p>
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                onOpenChange(false);
                navigate("/settings");
              }}
            >
              {t("accounts.openSettings")}
            </Button>
          </div>
        ) : null}

        {info ? (
          <div className="space-y-4">
            <div className="rounded-xl border border-primary/25 bg-primary/[0.04] p-4 text-center">
              <p className="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                {t("accounts.deviceCode")}
              </p>
              <p className="mt-1 font-mono text-3xl font-semibold tracking-[0.2em] text-primary">
                {info.userCode}
              </p>
              <div className="mt-3 flex justify-center gap-2">
                <Button variant="outline" size="sm" onClick={() => void copyCode()}>
                  <Copy className="h-3.5 w-3.5" />
                  {t("accounts.copyCode")}
                </Button>
                <Button size="sm" onClick={() => void openBrowser()}>
                  <ExternalLink className="h-3.5 w-3.5" />
                  {t("accounts.openBrowser")}
                </Button>
              </div>
            </div>

            <div className="flex items-center justify-center gap-2 text-xs text-muted-foreground">
              <Loader2 className="h-3.5 w-3.5 animate-spin text-primary" />
              {t("accounts.waiting")}
            </div>
            <p className="text-center text-[11px] text-muted-foreground">
              {t("accounts.deviceCodeHint")}
            </p>

            <Button variant="ghost" size="sm" className="w-full" onClick={() => void start()}>
              {t("common.retry")}
            </Button>
          </div>
        ) : starting ? (
          <div className="flex flex-col items-center gap-3 py-8 text-sm text-muted-foreground">
            <Loader2 className="h-5 w-5 animate-spin text-primary" />
            {t("common.loading")}
          </div>
        ) : null}

        {error ? (
          <div className="flex items-start gap-2 rounded-lg border border-destructive/30 bg-destructive/5 p-3 text-xs text-destructive">
            <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
            <span className="break-words">{error}</span>
          </div>
        ) : null}

        {clientId ? (
          <>
            <div className="flex items-center gap-3 py-1">
              <Separator className="flex-1" />
              <span className="text-[10px] uppercase tracking-wide text-muted-foreground">
                {t("accounts.browserFallback")}
              </span>
              <Separator className="flex-1" />
            </div>
            <Button
              variant="outline"
              className="w-full"
              loading={browserBusy}
              onClick={() => void browserLogin()}
            >
              <LogIn className="h-4 w-4" />
              {t("accounts.browserLogin")}
            </Button>
          </>
        ) : null}

        {isTauri() ? (
          <p className="flex items-center justify-center gap-1 text-[10px] text-muted-foreground">
            <Badge variant="outline" className="gap-1 text-[10px]">
              <Check className="h-3 w-3" />
              OAuth 2.0 Device Code
            </Badge>
          </p>
        ) : null}
      </DialogContent>
    </Dialog>
  );
}

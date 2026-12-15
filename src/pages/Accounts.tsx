import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import {
  AlertTriangle,
  Check,
  Copy,
  FolderOpen,
  MoreHorizontal,
  Pencil,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
  UserRound,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { PageHeader } from "@/components/common/PageHeader";
import { EmptyState } from "@/components/common/EmptyState";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { AccountAvatar } from "@/components/common/AccountAvatar";
import { MicrosoftLoginDialog } from "@/components/accounts/MicrosoftLoginDialog";
import { SkinEditor } from "@/components/accounts/SkinEditor";
import { api } from "@/lib/api";
import { copyText } from "@/lib/clipboard";
import { toastError } from "@/lib/errors";
import { relativeTime } from "@/lib/format";
import { useRetainedValue } from "@/lib/useRetainedValue";
import { useAppStore } from "@/stores/app";
import type { AccountRecord } from "@/types";

const NICK_RE = /^[A-Za-z0-9_]{3,16}$/;

export default function Accounts() {
  const { t } = useTranslation();
  const accounts = useAppStore((state) => state.accounts);
  const settings = useAppStore((state) => state.settings);
  const system = useAppStore((state) => state.system);
  const refreshAccounts = useAppStore((state) => state.refreshAccounts);
  const refreshSettings = useAppStore((state) => state.refreshSettings);
  const setActiveAccountLocal = useAppStore((state) => state.setActiveAccountLocal);

  const [msOpen, setMsOpen] = useState(false);
  const [offlineOpen, setOfflineOpen] = useState(false);
  const [offlineName, setOfflineName] = useState("");
  const [offlineBusy, setOfflineBusy] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [removeTarget, setRemoveTarget] = useState<AccountRecord | null>(null);
  const [skinAccount, setSkinAccount] = useState<AccountRecord | null>(null);
  const [renameTarget, setRenameTarget] = useState<AccountRecord | null>(null);
  const [renameName, setRenameName] = useState("");
  const [renameBusy, setRenameBusy] = useState(false);
  const shownSkinAccount = useRetainedValue(skinAccount);

  const activeId = settings?.activeAccount ?? null;

  const keyring = useQuery({
    queryKey: ["keyring-available"],
    queryFn: api.keyringAvailable,
    staleTime: 5 * 60_000,
  });

  const nickValid = NICK_RE.test(offlineName.trim());
  const nickTouched = offlineName.length > 0;
  const sorted = useMemo(
    () =>
      [...accounts].sort((a, b) => {
        if (a.id === activeId) return -1;
        if (b.id === activeId) return 1;
        return b.lastUsed - a.lastUsed;
      }),
    [accounts, activeId],
  );

  async function createOffline() {
    if (!nickValid) return;
    setOfflineBusy(true);
    try {
      await api.createOfflineAccount(offlineName.trim());
      await refreshAccounts();
      await refreshSettings();
      toast.success(t("common.success"));
      setOfflineOpen(false);
      setOfflineName("");
    } catch (error) {
      toastError(t, error);
    } finally {
      setOfflineBusy(false);
    }
  }

  async function setActive(account: AccountRecord) {
    setBusyId(account.id);
    try {
      await api.setActiveAccount(account.id);
      setActiveAccountLocal(account.id);
      await refreshAccounts();
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusyId(null);
    }
  }

  async function refresh(account: AccountRecord) {
    setBusyId(account.id);
    try {
      await api.refreshAccount(account.id);
      await refreshAccounts();
      toast.success(t("accounts.refreshed"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusyId(null);
    }
  }

  async function remove() {
    if (!removeTarget) return;
    setBusyId(removeTarget.id);
    try {
      await api.removeAccount(removeTarget.id);
      await refreshAccounts();
      await refreshSettings();
      toast.success(t("common.success"));
      setRemoveTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusyId(null);
    }
  }

  async function copy(value: string) {
    if (await copyText(value)) toast.success(t("accounts.copied"));
  }

  async function openSkinFolder() {
    const dir = system?.dataDir;
    if (!dir) return;
    try {
      await api.openPath(`${dir.replace(/[\\/]+$/, "")}/skins`);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function rename() {
    if (!renameTarget) return;
    const name = renameName.trim();
    if (!name || name === renameTarget.username) {
      setRenameTarget(null);
      return;
    }
    setRenameBusy(true);
    try {
      const updated = await api.renameOfflineAccount(renameTarget.id, name);
      const oldKey = `lunex.skin.presets.${renameTarget.id}`;
      const newKey = `lunex.skin.presets.${updated.id}`;
      const presets = localStorage.getItem(oldKey);
      if (presets) {
        localStorage.setItem(newKey, presets);
        localStorage.removeItem(oldKey);
      }
      await refreshAccounts();
      await refreshSettings();
      toast.success(t("accounts.renamed"));
      setRenameTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setRenameBusy(false);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-5 px-6 pb-10 pt-5">
      <PageHeader
        title={t("accounts.title")}
        description={t("accounts.subtitle")}
        actions={
          <>
            <Button variant="outline" onClick={() => setOfflineOpen(true)}>
              <Plus className="h-4 w-4" />
              {t("accounts.addOffline")}
            </Button>
            <Button onClick={() => setMsOpen(true)}>
              <UserRound className="h-4 w-4" />
              {t("accounts.addMicrosoft")}
            </Button>
          </>
        }
      />

      {keyring.data === false ? (
        <div className="flex items-start gap-2 rounded-[20px] bg-secondary-container/60 p-3 text-xs font-medium text-muted-foreground">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-amber-600" />
          {t("accounts.keyringUnavailable")}
        </div>
      ) : null}

      {!settings?.microsoftClientId ? (
        <div className="flex items-start gap-2 rounded-[20px] bg-secondary-container/60 p-3 text-xs font-medium text-muted-foreground">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600" />
          <span>
            <span className="font-medium text-foreground">
              {t("accounts.clientIdMissing")}.{" "}
            </span>
            {t("accounts.clientIdHint")}
          </span>
          <Button variant="link" size="sm" className="ml-auto h-auto shrink-0 p-0" asChild>
            <a href="#/settings">{t("accounts.openSettings")}</a>
          </Button>
        </div>
      ) : null}

      {sorted.length === 0 ? (
        <EmptyState
          icon={UserRound}
          title={t("accounts.noAccounts")}
          description={t("accounts.noAccountsDesc")}
          action={
            <div className="flex flex-wrap justify-center gap-2">
              <Button onClick={() => setMsOpen(true)}>
                <UserRound className="h-4 w-4" />
                {t("accounts.addMicrosoft")}
              </Button>
              <Button variant="outline" onClick={() => setOfflineOpen(true)}>
                <Plus className="h-4 w-4" />
                {t("accounts.addOffline")}
              </Button>
            </div>
          }
        />
      ) : (
        <div className="grid gap-3 sm:grid-cols-2">
          {sorted.map((account) => {
            const active = account.id === activeId;
            return (
              <Card
                key={account.id}
                className={active ? "bg-secondary-container" : undefined}
              >
                <CardContent className="space-y-3 p-5">
                  <div className="flex items-start gap-3">
                    <AccountAvatar account={account} className="h-12 w-12 rounded-full" />
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <p className="truncate text-sm font-semibold">{account.username}</p>
                        {active ? (
                          <Badge variant="success" className="gap-0.5 text-[10px]">
                            <Check className="h-2.5 w-2.5" />
                            {t("accounts.active")}
                          </Badge>
                        ) : null}
                      </div>
                      <div className="mt-0.5 flex flex-wrap items-center gap-1">
                        <Badge variant="outline" className="text-[10px]">
                          {account.kind === "microsoft"
                            ? t("accounts.microsoft")
                            : t("accounts.offline")}
                        </Badge>
                        <span className="text-[11px] text-muted-foreground">
                          {relativeTime(account.lastUsed)}
                        </span>
                      </div>
                    </div>

                    <DropdownMenu>
                      <DropdownMenuTrigger asChild>
                        <Button variant="ghost" size="icon-sm">
                          <MoreHorizontal className="h-4 w-4" />
                        </Button>
                      </DropdownMenuTrigger>
                      <DropdownMenuContent align="end" className="w-56">
                        {account.kind === "offline" ? (
                          <DropdownMenuItem
                            onSelect={() => {
                              setRenameTarget(account);
                              setRenameName(account.username);
                            }}
                          >
                            <Pencil />
                            {t("accounts.rename")}
                          </DropdownMenuItem>
                        ) : (
                          <DropdownMenuItem
                            onSelect={() => void refresh(account)}
                            disabled={busyId === account.id}
                          >
                            <RefreshCw />
                            {t("accounts.refresh")}
                          </DropdownMenuItem>
                        )}
                        <DropdownMenuItem onSelect={() => void copy(account.username)}>
                          <Copy />
                          {t("accounts.copyNickname")}
                        </DropdownMenuItem>
                        <DropdownMenuItem onSelect={() => void copy(account.uuid)}>
                          <Copy />
                          {t("accounts.copyUuid")}
                        </DropdownMenuItem>
                        {account.kind === "offline" ? (
                          <DropdownMenuItem onSelect={() => void openSkinFolder()}>
                            <FolderOpen />
                            {t("accounts.openSkinFolder")}
                          </DropdownMenuItem>
                        ) : null}
                        <DropdownMenuSeparator />
                        <DropdownMenuItem
                          destructive
                          onSelect={() => setRemoveTarget(account)}
                        >
                          <Trash2 />
                          {t("accounts.remove")}
                        </DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </div>

                  <p className="truncate font-mono text-[10px] text-muted-foreground">
                    {t("accounts.uuid")}: {account.uuid}
                  </p>

                  <div className="flex items-center gap-1.5">
                    {!active ? (
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => void setActive(account)}
                        disabled={busyId === account.id}
                      >
                        {t("accounts.setActive")}
                      </Button>
                    ) : (
                      <Button size="sm" variant="secondary" disabled>
                        <Check className="h-3.5 w-3.5" />
                        {t("accounts.active")}
                      </Button>
                    )}
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => setSkinAccount(account)}
                    >
                      {t("accounts.skin")}
                    </Button>
                    {account.kind === "microsoft" ? (
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => void refresh(account)}
                        loading={busyId === account.id}
                      >
                        <RefreshCw className="h-3.5 w-3.5" />
                      </Button>
                    ) : null}
                  </div>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}

      <MicrosoftLoginDialog open={msOpen} onOpenChange={setMsOpen} />

      <Dialog open={offlineOpen} onOpenChange={setOfflineOpen}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("accounts.offlineTitle")}</DialogTitle>
            <DialogDescription>{t("accounts.offlineDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-2">
            <Label htmlFor="offline-name">{t("accounts.username")}</Label>
            <Input
              id="offline-name"
              value={offlineName}
              onChange={(event) => setOfflineName(event.target.value)}
              placeholder={t("accounts.usernamePlaceholder")}
              maxLength={16}
              onKeyDown={(event) => {
                if (event.key === "Enter" && nickValid) void createOffline();
              }}
            />
            <p
              className={
                nickTouched && !nickValid
                  ? "text-[11px] text-destructive"
                  : "text-[11px] text-muted-foreground"
              }
            >
              {t("accounts.usernameHint")}
            </p>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setOfflineOpen(false)}>
              {t("common.cancel")}
            </Button>
            <Button
              loading={offlineBusy}
              disabled={!nickValid}
              onClick={() => void createOffline()}
            >
              {t("accounts.create")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!renameTarget}
        onOpenChange={(openState) => !openState && setRenameTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("accounts.renameTitle")}</DialogTitle>
            <DialogDescription>{t("accounts.renameDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-2">
            <Label htmlFor="rename-nick">{t("accounts.username")}</Label>
            <Input
              id="rename-nick"
              value={renameName}
              onChange={(event) => setRenameName(event.target.value)}
              placeholder={t("accounts.usernamePlaceholder")}
              maxLength={16}
              onKeyDown={(event) => {
                if (event.key === "Enter") void rename();
              }}
            />
            <p className="text-[11px] text-muted-foreground">
              {t("accounts.usernameHint")}
            </p>
            <p className="rounded-xl bg-secondary-container/60 p-3 text-[11px] font-medium text-muted-foreground">
              {t("accounts.renameWarning")}
            </p>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setRenameTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              loading={renameBusy}
              disabled={
                !NICK_RE.test(renameName.trim()) ||
                renameName.trim() === renameTarget?.username
              }
              onClick={() => void rename()}
            >
              {t("accounts.rename")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <SkinEditor
        account={shownSkinAccount}
        open={!!skinAccount}
        onOpenChange={(openState) => !openState && setSkinAccount(null)}
      />

      <ConfirmDialog
        open={!!removeTarget}
        onOpenChange={(openState) => !openState && setRemoveTarget(null)}
        title={t("accounts.removeConfirm")}
        description={t("accounts.removeDesc")}
        confirmLabel={t("common.delete")}
        cancelLabel={t("common.cancel")}
        destructive
        loading={!!removeTarget && busyId === removeTarget.id}
        onConfirm={() => void remove()}
      />
    </div>
  );
}

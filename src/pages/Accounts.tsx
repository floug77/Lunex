import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import {
  AlertTriangle,
  Check,
  KeyRound,
  LogOut,
  Mail,
  MoreHorizontal,
  Pencil,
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
import { LunexAccountDialog } from "@/components/accounts/LunexAccountDialog";
import { SkinEditor } from "@/components/accounts/SkinEditor";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { relativeTime } from "@/lib/format";
import { useAppStore } from "@/stores/app";
import type { AccountRecord } from "@/types";

const NICK_RE = /^[A-Za-z0-9_]{3,16}$/;

export default function Accounts() {
  const { t } = useTranslation();
  const accounts = useAppStore((state) => state.accounts);
  const settings = useAppStore((state) => state.settings);
  const refreshAccounts = useAppStore((state) => state.refreshAccounts);
  const refreshSettings = useAppStore((state) => state.refreshSettings);
  const setActiveAccountLocal = useAppStore((state) => state.setActiveAccountLocal);

  const [msOpen, setMsOpen] = useState(false);
  const [lunexOpen, setLunexOpen] = useState(false);
  const [lunexMode, setLunexMode] = useState<"login" | "register">("login");
  const [lunexName, setLunexName] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [removeTarget, setRemoveTarget] = useState<AccountRecord | null>(null);
  const [skinAccount, setSkinAccount] = useState<AccountRecord | null>(null);
  const [renameTarget, setRenameTarget] = useState<AccountRecord | null>(null);
  const [renameName, setRenameName] = useState("");
  const [renameBusy, setRenameBusy] = useState(false);
  const [emailTarget, setEmailTarget] = useState<AccountRecord | null>(null);
  const [emailValue, setEmailValue] = useState("");
  const [emailBusy, setEmailBusy] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<AccountRecord | null>(null);
  const [deletePassword, setDeletePassword] = useState("");
  const [deleteBusy, setDeleteBusy] = useState(false);

  const activeId = settings?.activeAccount ?? null;

  const keyring = useQuery({
    queryKey: ["keyring-available"],
    queryFn: api.keyringAvailable,
    staleTime: 5 * 60_000,
  });

  const lunexAccount = accounts.find(
    (account) => account.kind === "offline" && account.lunexAccountId,
  );
  const lunexInfo = useQuery({
    queryKey: ["lunex-account-info", lunexAccount?.id],
    queryFn: () => api.lunexAccountInfo(lunexAccount!.id),
    enabled: Boolean(lunexAccount),
    staleTime: 60_000,
  });
  const [verifyBusy, setVerifyBusy] = useState(false);

  const sorted = useMemo(
    () =>
      [...accounts].sort((a, b) => {
        if (a.id === activeId) return -1;
        if (b.id === activeId) return 1;
        return b.lastUsed - a.lastUsed;
      }),
    [accounts, activeId],
  );

  async function resendVerification() {
    if (!lunexAccount || verifyBusy) return;
    setVerifyBusy(true);
    try {
      await api.lunexResendVerification(lunexAccount.id);
      toast.success(t("accounts.lunexVerifySent"));
      await lunexInfo.refetch();
    } catch (error) {
      toastError(t, error);
    } finally {
      setVerifyBusy(false);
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

  function openLunex(mode: "login" | "register", name = "") {
    setLunexMode(mode);
    setLunexName(name);
    setLunexOpen(true);
  }

  async function unlinkLunex(account: AccountRecord) {
    setBusyId(account.id);
    try {
      await api.lunexLogout(account.id);
      await refreshAccounts();
      const gate = await api.lunexGateStatus();
      if (!gate) void useAppStore.getState().checkLunexGate();
      toast.success(t("accounts.lunexUnlinked"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusyId(null);
    }
  }

  function openRename(account: AccountRecord) {
    setRenameTarget(account);
    setRenameName(account.username);
  }

  async function renameLunex() {
    if (!renameTarget || !NICK_RE.test(renameName.trim())) return;
    setRenameBusy(true);
    try {
      await api.lunexRename(renameTarget.id, renameName.trim());
      await refreshAccounts();
      toast.success(t("accounts.lunexRenamed"));
      setRenameTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setRenameBusy(false);
    }
  }

  function openEmail(account: AccountRecord) {
    setEmailTarget(account);
    setEmailValue(lunexInfo.data?.account.email ?? "");
  }

  const emailValid = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(emailValue.trim());

  async function saveEmail() {
    if (!emailTarget || !emailValid) return;
    setEmailBusy(true);
    try {
      const outcome = await api.lunexSetEmail(emailTarget.id, emailValue.trim());
      if (outcome.account.emailVerified) {
        toast.success(t("accounts.lunexEmailVerified"));
      } else if (outcome.emailVerificationSent) {
        toast.success(t("accounts.lunexVerifySent"));
      } else {
        toast.warning(t("accounts.lunexVerifyUnavailable"));
      }
      await lunexInfo.refetch();
      setEmailTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setEmailBusy(false);
    }
  }

  function openDelete(account: AccountRecord) {
    setDeleteTarget(account);
    setDeletePassword("");
  }

  async function deleteLunex() {
    if (!deleteTarget || deletePassword.length < 8) return;
    setDeleteBusy(true);
    try {
      await api.lunexDeleteAccount(deleteTarget.id, deletePassword);
      await refreshAccounts();
      const gate = await api.lunexGateStatus();
      if (!gate) void useAppStore.getState().checkLunexGate();
      toast.success(t("accounts.lunexDeleted"));
      setDeleteTarget(null);
    } catch (error) {
      toastError(t, error);
    } finally {
      setDeleteBusy(false);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-5 px-6 pb-10 pt-5">
      <PageHeader
        title={t("accounts.title")}
        description={t("accounts.subtitle")}
        actions={
          <>
            <Button variant="outline" onClick={() => openLunex("login")}>
              <KeyRound className="h-4 w-4" />
              {t("accounts.addLunex")}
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

      {lunexInfo.data?.account.email &&
      !lunexInfo.data.account.emailVerified ? (
        <div className="flex flex-wrap items-start gap-2 rounded-[20px] bg-secondary-container/60 p-3 text-xs font-medium text-muted-foreground">
          <Mail className="mt-0.5 h-4 w-4 shrink-0 text-amber-600" />
          <span className="min-w-0 flex-1">
            <span className="font-medium text-foreground">
              {t("accounts.lunexEmailUnverified")}.{" "}
            </span>
            {t("accounts.lunexVerificationHint")}
          </span>
          <Button
            variant="link"
            size="sm"
            className="h-auto shrink-0 p-0"
            loading={verifyBusy}
            onClick={() => void resendVerification()}
          >
            {t("accounts.lunexResend")}
          </Button>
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
              <Button variant="outline" onClick={() => openLunex("register")}>
                <KeyRound className="h-4 w-4" />
                {t("accounts.addLunex")}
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
                        {account.lunexAccountId ? (
                          <Badge variant="secondary" className="text-[10px]">
                            {t("accounts.lunexBadge")}
                          </Badge>
                        ) : null}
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
                      <DropdownMenuContent align="end" className="w-52">
                        {!active ? (
                          <DropdownMenuItem
                            onSelect={() => void setActive(account)}
                            disabled={busyId === account.id}
                          >
                            <Check />
                            {t("accounts.setActive")}
                          </DropdownMenuItem>
                        ) : null}
                        <DropdownMenuItem onSelect={() => setSkinAccount(account)}>
                          <UserRound />
                          {t("accounts.skinEditor")}
                        </DropdownMenuItem>
                        {account.lunexAccountId ? (
                          <>
                            <DropdownMenuItem onSelect={() => openEmail(account)}>
                              <Mail />
                              {t("accounts.lunexEmailAction")}
                            </DropdownMenuItem>
                            <DropdownMenuItem onSelect={() => openRename(account)}>
                              <Pencil />
                              {t("accounts.lunexRename")}
                            </DropdownMenuItem>
                            <DropdownMenuItem
                              onSelect={() => void unlinkLunex(account)}
                              disabled={busyId === account.id}
                            >
                              <LogOut />
                              {t("accounts.lunexUnlink")}
                            </DropdownMenuItem>
                            <DropdownMenuItem
                              destructive
                              onSelect={() => openDelete(account)}
                            >
                              <Trash2 />
                              {t("accounts.lunexDelete")}
                            </DropdownMenuItem>
                          </>
                        ) : null}
                        {account.kind === "microsoft" ? (
                          <DropdownMenuItem
                            onSelect={() => void refresh(account)}
                            disabled={busyId === account.id}
                          >
                            <RefreshCw />
                            {t("accounts.refresh")}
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

      <LunexAccountDialog
        open={lunexOpen}
        onOpenChange={setLunexOpen}
        initialMode={lunexMode}
        initialName={lunexName}
      />

      <Dialog
        open={!!renameTarget}
        onOpenChange={(openState) => !openState && setRenameTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("accounts.lunexRenameTitle")}</DialogTitle>
            <DialogDescription>{t("accounts.lunexRenameDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-2">
            <Label htmlFor="lunex-rename">{t("accounts.username")}</Label>
            <Input
              id="lunex-rename"
              value={renameName}
              onChange={(event) => setRenameName(event.target.value)}
              maxLength={16}
              onKeyDown={(event) => {
                if (event.key === "Enter") void renameLunex();
              }}
            />
            <p
              className={
                renameName.length > 0 && !NICK_RE.test(renameName.trim())
                  ? "text-[11px] text-destructive"
                  : "text-[11px] text-muted-foreground"
              }
            >
              {t("accounts.usernameHint")}
            </p>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setRenameTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              loading={renameBusy}
              disabled={!NICK_RE.test(renameName.trim())}
              onClick={() => void renameLunex()}
            >
              {t("common.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!emailTarget}
        onOpenChange={(openState) => !openState && setEmailTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("accounts.lunexEmailTitle")}</DialogTitle>
            <DialogDescription>{t("accounts.lunexEmailDesc")}</DialogDescription>
          </DialogHeader>
          <div className="space-y-2">
            <Label htmlFor="lunex-email">{t("accounts.lunexEmail")}</Label>
            <Input
              id="lunex-email"
              type="email"
              value={emailValue}
              onChange={(event) => setEmailValue(event.target.value)}
              placeholder="you@example.com"
              maxLength={254}
              autoComplete="email"
              onKeyDown={(event) => {
                if (event.key === "Enter") void saveEmail();
              }}
            />
            <p className="text-[11px] text-muted-foreground">
              {t("accounts.lunexEmailHint")}
            </p>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setEmailTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              loading={emailBusy}
              disabled={!emailValid}
              onClick={() => void saveEmail()}
            >
              {t("common.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={!!deleteTarget}
        onOpenChange={(openState) => !openState && setDeleteTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>{t("accounts.lunexDeleteTitle")}</DialogTitle>
            <DialogDescription>
              {t("accounts.lunexDeleteDesc", { name: deleteTarget?.username ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-2">
            <Label htmlFor="lunex-delete-password">
              {t("accounts.lunexPassword")}
            </Label>
            <Input
              id="lunex-delete-password"
              type="password"
              value={deletePassword}
              onChange={(event) => setDeletePassword(event.target.value)}
              autoComplete="current-password"
              onKeyDown={(event) => {
                if (event.key === "Enter") void deleteLunex();
              }}
            />
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              loading={deleteBusy}
              disabled={deletePassword.length < 8}
              onClick={() => void deleteLunex()}
            >
              {t("common.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <SkinEditor
        account={skinAccount}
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

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { LogIn, UserPlus } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Segmented } from "@/components/ui/segmented";
import { SmoothHeight } from "@/components/common/SmoothHeight";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { useAppStore } from "@/stores/app";

const NICK_RE = /^[A-Za-z0-9_]{3,16}$/;

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialMode?: "login" | "register";
  initialName?: string;
}

export function LunexAccountDialog({
  open,
  onOpenChange,
  initialMode = "login",
  initialName = "",
}: Props) {
  const { t } = useTranslation();
  const refreshAccounts = useAppStore((state) => state.refreshAccounts);
  const refreshSettings = useAppStore((state) => state.refreshSettings);

  const [mode, setMode] = useState<"login" | "register">(initialMode);
  const [name, setName] = useState(initialName);
  const [password, setPassword] = useState("");
  const [email, setEmail] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setMode(initialMode);
    setName(initialName);
    setPassword("");
    setEmail("");
  }, [open, initialMode, initialName]);

  const nickValid = NICK_RE.test(name.trim());
  const passwordValid = password.length >= 8 && password.length <= 128;
  const canSubmit = nickValid && passwordValid && !busy;

  async function submit() {
    if (!canSubmit) return;
    setBusy(true);
    try {
      if (mode === "register") {
        const outcome = await api.lunexRegister(
          name.trim(),
          password,
          email.trim() ? email.trim() : null,
        );
        if (email.trim()) {
          if (outcome.emailVerificationSent) {
            toast.success(t("accounts.lunexVerifySent"));
          } else {
            toast.warning(t("accounts.lunexVerifyUnavailable"));
          }
        }
      } else {
        await api.lunexLogin(name.trim(), password);
      }
      await refreshAccounts();
      await refreshSettings();
      toast.success(t("accounts.lunexSuccess"));
      onOpenChange(false);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>{t("accounts.lunexTitle")}</DialogTitle>
          <DialogDescription>{t("accounts.lunexDesc")}</DialogDescription>
        </DialogHeader>

        <Segmented
          value={mode}
          onChange={setMode}
          disabled={busy}
          className="w-full"
          options={[
            { value: "login", label: t("accounts.lunexLoginTab"), icon: LogIn },
            { value: "register", label: t("accounts.lunexRegisterTab"), icon: UserPlus },
          ]}
        />

        <SmoothHeight>
          <div
            key={mode}
            className="animate-in fade-in-0 slide-in-from-bottom-1 space-y-3 pt-3 duration-200"
          >
            <div className="space-y-2">
              <Label htmlFor="lunex-name">{t("accounts.username")}</Label>
              <Input
                id="lunex-name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder={t("accounts.usernamePlaceholder")}
                maxLength={16}
                autoComplete="username"
              />
              <p
                className={
                  name.length > 0 && !nickValid
                    ? "text-[11px] text-destructive"
                    : "text-[11px] text-muted-foreground"
                }
              >
                {t("accounts.usernameHint")}
              </p>
            </div>

            <div className="space-y-2">
              <Label htmlFor="lunex-password">{t("accounts.lunexPassword")}</Label>
              <Input
                id="lunex-password"
                type="password"
                value={password}
                onChange={(event) => setPassword(event.target.value)}
                placeholder={t("accounts.lunexPasswordPlaceholder")}
                maxLength={128}
                autoComplete={mode === "register" ? "new-password" : "current-password"}
                onKeyDown={(event) => {
                  if (event.key === "Enter") void submit();
                }}
              />
              <p
                className={
                  password.length > 0 && !passwordValid
                    ? "text-[11px] text-destructive"
                    : "text-[11px] text-muted-foreground"
                }
              >
                {t("accounts.lunexPasswordHint")}
              </p>
            </div>

            {mode === "register" ? (
              <div className="animate-in fade-in-0 slide-in-from-top-1 space-y-2 duration-200">
                <Label htmlFor="lunex-email">{t("accounts.lunexEmail")}</Label>
                <Input
                  id="lunex-email"
                  type="email"
                  value={email}
                  onChange={(event) => setEmail(event.target.value)}
                  placeholder="you@example.com"
                  maxLength={254}
                  autoComplete="email"
                />
                <p className="text-[11px] text-muted-foreground">
                  {t("accounts.lunexEmailHint")}
                </p>
              </div>
            ) : null}
          </div>
        </SmoothHeight>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button loading={busy} disabled={!canSubmit} onClick={() => void submit()}>
            <span key={mode} className="animate-in fade-in-0 duration-200">
              {mode === "register"
                ? t("accounts.lunexRegister")
                : t("accounts.lunexLogin")}
            </span>
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

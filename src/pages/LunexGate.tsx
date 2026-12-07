import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowLeft, KeyRound, LogIn, Mail, UserPlus } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Segmented } from "@/components/ui/segmented";
import { SmoothHeight } from "@/components/common/SmoothHeight";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { useAppStore } from "@/stores/app";

const NICK_RE = /^[A-Za-z0-9_]{3,16}$/;

type Mode = "login" | "register" | "forgot";

export default function LunexGate() {
  const { t } = useTranslation();
  const completeLunexGate = useAppStore((state) => state.completeLunexGate);
  const gateError = useAppStore((state) => state.lunexGateError);

  const [mode, setMode] = useState<Mode>("login");
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [email, setEmail] = useState("");
  const [busy, setBusy] = useState(false);
  const [forgotSent, setForgotSent] = useState(false);

  const nickValid = NICK_RE.test(name.trim());
  const passwordValid = password.length >= 8 && password.length <= 128;
  const emailValid =
    email.trim().length === 0 || /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim());
  const canSubmit =
    mode === "forgot"
      ? email.trim().length > 0 && emailValid && !busy
      : nickValid && passwordValid && emailValid && !busy;

  function switchMode(next: Mode) {
    if (busy) return;
    setMode(next);
    setForgotSent(false);
  }

  async function submit() {
    if (!canSubmit) return;
    setBusy(true);
    try {
      if (mode === "forgot") {
        await api.lunexForgotPassword(email.trim());
        setForgotSent(true);
        return;
      }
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
      const account = await api.lunexGateStatus();
      if (!account) {
        throw new Error(t("accounts.lunexAccountRequired"));
      }
      completeLunexGate(account);
      toast.success(t("accounts.lunexSuccess"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex min-h-full items-center justify-center bg-background p-6">
      <Card className="w-full max-w-md overflow-hidden rounded-[28px]">
        <div className="flex items-center gap-3 bg-primary-container px-6 py-5 text-primary-on-container">
          <img src="/logo.svg" alt="Lunex" className="h-10 w-10" />
          <div className="min-w-0 flex-1">
            <p className="text-base font-extrabold">{t("accounts.lunexGateTitle")}</p>
            <p className="text-[11px] font-semibold opacity-75">
              {t("accounts.lunexGateDesc")}
            </p>
          </div>
        </div>

        <CardContent className="p-6">
          <SmoothHeight>
            <div className="space-y-4">
              {gateError ? (
                <p className="rounded-xl bg-destructive/10 p-3 text-xs text-destructive">
                  {gateError}
                </p>
              ) : null}

              {mode === "forgot" ? (
                <div className="animate-in fade-in-0 slide-in-from-bottom-1 space-y-4 duration-200">
                  <div className="space-y-1.5">
                    <h1 className="text-lg font-extrabold">
                      {t("accounts.lunexForgotTitle")}
                    </h1>
                    <p className="text-xs text-muted-foreground">
                      {t("accounts.lunexForgotDesc")}
                    </p>
                  </div>
                  {forgotSent ? (
                    <p className="rounded-xl bg-secondary-container/60 p-3 text-xs font-medium">
                      {t("accounts.lunexForgotSent")}
                    </p>
                  ) : (
                    <div className="space-y-2">
                      <Label htmlFor="lunex-gate-forgot-email">
                        {t("accounts.lunexEmail")}
                      </Label>
                      <Input
                        id="lunex-gate-forgot-email"
                        type="email"
                        value={email}
                        onChange={(event) => setEmail(event.target.value)}
                        placeholder="you@example.com"
                        maxLength={254}
                        autoComplete="email"
                        onKeyDown={(event) => {
                          if (event.key === "Enter") void submit();
                        }}
                      />
                    </div>
                  )}
                  <div className="flex items-center justify-between gap-2 pt-1">
                    <Button variant="ghost" size="sm" onClick={() => switchMode("login")}>
                      <ArrowLeft className="h-4 w-4" />
                      {t("accounts.lunexBack")}
                    </Button>
                    {!forgotSent ? (
                      <Button
                        loading={busy}
                        disabled={!canSubmit}
                        onClick={() => void submit()}
                      >
                        <Mail className="h-4 w-4" />
                        {t("accounts.lunexForgotSend")}
                      </Button>
                    ) : null}
                  </div>
                </div>
              ) : (
                <div className="space-y-4">
                  <Segmented
                    value={mode === "register" ? "register" : "login"}
                    onChange={(value) => switchMode(value)}
                    disabled={busy}
                    className="w-full"
                    options={[
                      {
                        value: "login",
                        label: t("accounts.lunexLoginTab"),
                        icon: LogIn,
                      },
                      {
                        value: "register",
                        label: t("accounts.lunexRegisterTab"),
                        icon: UserPlus,
                      },
                    ]}
                  />

                  <div
                    key={mode}
                    className="animate-in fade-in-0 slide-in-from-bottom-1 space-y-4 duration-200"
                  >
                    <div className="space-y-2">
                      <Label htmlFor="lunex-gate-name">{t("accounts.username")}</Label>
                      <Input
                        id="lunex-gate-name"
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
                      <Label htmlFor="lunex-gate-password">
                        {t("accounts.lunexPassword")}
                      </Label>
                      <Input
                        id="lunex-gate-password"
                        type="password"
                        value={password}
                        onChange={(event) => setPassword(event.target.value)}
                        placeholder={t("accounts.lunexPasswordPlaceholder")}
                        maxLength={128}
                        autoComplete={
                          mode === "register" ? "new-password" : "current-password"
                        }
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
                        <Label htmlFor="lunex-gate-email">{t("accounts.lunexEmail")}</Label>
                        <Input
                          id="lunex-gate-email"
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

                  <div className="flex items-center justify-between gap-2 pt-1">
                    {mode === "login" ? (
                      <Button variant="ghost" size="sm" onClick={() => switchMode("forgot")}>
                        <KeyRound className="h-4 w-4" />
                        {t("accounts.lunexForgot")}
                      </Button>
                    ) : (
                      <span />
                    )}
                    <Button
                      loading={busy}
                      disabled={!canSubmit}
                      onClick={() => void submit()}
                    >
                      <span key={mode} className="animate-in fade-in-0 duration-200">
                        {mode === "register"
                          ? t("accounts.lunexRegister")
                          : t("accounts.lunexLogin")}
                      </span>
                    </Button>
                  </div>
                </div>
              )}
            </div>
          </SmoothHeight>
        </CardContent>
      </Card>
    </div>
  );
}

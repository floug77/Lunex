import { useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useQuery } from "@tanstack/react-query";
import { toast } from "sonner";
import {
  ArrowRight,
  Boxes,
  Check,
  Coffee,
  Languages,
  Loader2,
  LogIn,
  Monitor,
  Moon,
  Sun,
  UserRound,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { MicrosoftLoginDialog } from "@/components/accounts/MicrosoftLoginDialog";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { loaderLabel } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import type { Settings } from "@/types";

const LANGUAGES = [
  { value: "ru", label: "Русский" },
  { value: "en", label: "English" },
];

const THEMES = [
  { value: "light", key: "settings.theme.light", icon: Sun },
  { value: "dark", key: "settings.theme.dark", icon: Moon },
  { value: "system", key: "settings.theme.systemShort", icon: Monitor },
] as const;

const STEPS = 4;

export default function Onboarding() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const settings = useAppStore((state) => state.settings);
  const accounts = useAppStore((state) => state.accounts);
  const setSettings = useAppStore((state) => state.setSettings);
  const refreshInstances = useAppStore((state) => state.refreshInstances);
  const refreshAccounts = useAppStore((state) => state.refreshAccounts);
  const refreshSettings = useAppStore((state) => state.refreshSettings);
  const setSelected = useAppStore((state) => state.setSelectedInstance);

  const [step, setStep] = useState(0);
  const [busy, setBusy] = useState(false);
  const [msOpen, setMsOpen] = useState(false);
  const [nick, setNick] = useState("");
  const [offlineBusy, setOfflineBusy] = useState(false);
  const [instanceName, setInstanceName] = useState("");
  const [gameVersion, setGameVersion] = useState("");
  const [loaderKind, setLoaderKind] = useState("vanilla");

  const manifest = useQuery({
    queryKey: ["version-manifest"],
    queryFn: api.getVersionManifest,
    staleTime: 10 * 60_000,
    enabled: step === 3,
  });

  const java = useQuery({
    queryKey: ["java-list"],
    queryFn: api.listJava,
    staleTime: 60_000,
    enabled: step === 2,
  });

  const versions = useMemo(
    () => (manifest.data?.versions ?? []).filter((v) => v.type === "release"),
    [manifest.data],
  );

  const activeAccount = accounts.find(
    (account) => account.id === settings?.activeAccount,
  );

  async function patch(patchValue: Partial<Settings>) {
    if (!settings) return;
    const next = { ...settings, ...patchValue };
    setSettings(next);
    try {
      const saved = await api.saveSettings(next);
      setSettings(saved);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function createOffline() {
    if (!nick.trim() || offlineBusy) return;
    setOfflineBusy(true);
    try {
      await api.createOfflineAccount(nick.trim());
      await refreshAccounts();
      await refreshSettings();
      setNick("");
      toast.success(t("common.success"));
    } catch (error) {
      toastError(t, error);
    } finally {
      setOfflineBusy(false);
    }
  }

  async function finish(createInstance: boolean) {
    if (!settings || busy) return;
    setBusy(true);
    try {
      if (createInstance && instanceName.trim() && gameVersion) {
        const instance = await api.createInstance({
          name: instanceName.trim(),
          gameVersion,
          loaderKind,
          loaderVersion: "",
          group: null,
          iconPath: null,
          memoryMaxMb: settings.memoryMaxMb,
        });
        setSelected(instance.id);
        await refreshInstances();
      }
      const saved = await api.saveSettings({ ...settings, onboarded: true });
      setSettings(saved);
      navigate("/");
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  if (!settings) return null;

  return (
    <div className="flex min-h-full items-center justify-center bg-background p-6">
      <Card className="w-full max-w-2xl overflow-hidden rounded-[32px]">
        <div className="flex items-center gap-3 bg-primary-container px-6 py-5 text-primary-on-container">
          <span className="flex h-11 w-11 items-center justify-center rounded-2xl bg-primary text-primary-foreground">
            <Boxes className="h-6 w-6" strokeWidth={2.4} />
          </span>
          <div className="min-w-0 flex-1">
            <p className="text-base font-extrabold">{t("onboarding.title")}</p>
            <p className="text-[11px] font-semibold opacity-70">
              {t("onboarding.step", { current: step + 1, total: STEPS })}
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            {Array.from({ length: STEPS }).map((_, index) => (
              <span
                key={index}
                className={cn(
                  "h-1.5 rounded-full transition-[width,background-color] duration-500 ease-out",
                  index === step
                    ? "w-6 bg-primary"
                    : index < step
                      ? "w-3 bg-primary/50"
                      : "w-3 bg-primary/20",
                )}
              />
            ))}
          </div>
        </div>

        <CardContent className="space-y-7 p-7">
          {step === 0 ? (
            <div className="space-y-6">
              <div className="space-y-1.5">
                <h1 className="text-2xl font-extrabold tracking-tight">
                  {t("onboarding.welcomeTitle")}
                </h1>
                <p className="text-sm text-muted-foreground">
                  {t("onboarding.welcomeDesc")}
                </p>
              </div>

              <div className="grid gap-4 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label className="flex h-5 items-center gap-1.5">
                    <Languages className="h-3.5 w-3.5 text-muted-foreground" />
                    {t("settings.language")}
                  </Label>
                  <Select
                    value={settings.language}
                    onValueChange={(value) => void patch({ language: value })}
                  >
                    <SelectTrigger>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {LANGUAGES.map((language) => (
                        <SelectItem key={language.value} value={language.value}>
                          {language.label}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="space-y-2">
                  <Label className="flex h-5 items-center gap-1.5">
                    <Sun className="h-3.5 w-3.5 text-muted-foreground" />
                    {t("settings.theme")}
                  </Label>
                  <Segmented
                    value={settings.theme}
                    onChange={(theme) => void patch({ theme })}
                    size="sm"
                    options={THEMES.map((theme) => ({
                      value: theme.value,
                      label: t(theme.key),
                      icon: theme.icon,
                    }))}
                  />
                </div>
              </div>
            </div>
          ) : null}

          {step === 1 ? (
            <div className="space-y-5">
              <div className="space-y-1.5">
                <h1 className="text-2xl font-extrabold tracking-tight">
                  {t("onboarding.accountTitle")}
                </h1>
                <p className="text-sm text-muted-foreground">
                  {t("onboarding.accountDesc")}
                </p>
              </div>

              {activeAccount ? (
                <div className="flex items-center gap-3 rounded-[24px] bg-accent p-4">
                  <span className="flex h-10 w-10 items-center justify-center rounded-full bg-primary text-primary-foreground">
                    <Check className="h-4 w-4" />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-bold">
                      {activeAccount.username}
                    </p>
                    <p className="text-[11px] font-medium text-muted-foreground">
                      {activeAccount.kind === "microsoft"
                        ? "Microsoft"
                        : t("accounts.offline")}
                    </p>
                  </div>
                  <Badge variant="success">{t("onboarding.ready")}</Badge>
                </div>
              ) : (
                <>
                  <Button
                    variant="outline"
                    className="w-full justify-start"
                    onClick={() => setMsOpen(true)}
                  >
                    <LogIn className="h-4 w-4" />
                    {t("accounts.addMicrosoft")}
                  </Button>
                  <div className="flex items-center gap-3">
                    <div className="h-px flex-1 bg-border" />
                    <span className="text-[11px] uppercase tracking-wide text-muted-foreground">
                      {t("common.or")}
                    </span>
                    <div className="h-px flex-1 bg-border" />
                  </div>
                  <div className="flex gap-2">
                    <Input
                      value={nick}
                      onChange={(event) => setNick(event.target.value)}
                      placeholder={t("accounts.usernamePlaceholder")}
                      maxLength={16}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") void createOffline();
                      }}
                    />
                    <Button
                      variant="secondary"
                      loading={offlineBusy}
                      disabled={!nick.trim()}
                      onClick={() => void createOffline()}
                    >
                      <UserRound className="h-4 w-4" />
                      {t("accounts.addOffline")}
                    </Button>
                  </div>
                </>
              )}

              <p className="text-[11px] text-muted-foreground">
                {t("onboarding.accountMicrosoftHint")}
              </p>
            </div>
          ) : null}

          {step === 2 ? (
            <div className="space-y-5">
              <div className="space-y-1.5">
                <h1 className="text-2xl font-extrabold tracking-tight">
                  {t("onboarding.javaTitle")}
                </h1>
                <p className="text-sm text-muted-foreground">
                  {t("onboarding.javaDesc")}
                </p>
              </div>

              {java.isPending ? (
                <div className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  {t("onboarding.javaSearching")}
                </div>
              ) : (java.data?.length ?? 0) === 0 ? (
                <div className="space-y-3 rounded-[24px] bg-surface-low p-4">
                  <p className="text-sm">{t("onboarding.javaMissing")}</p>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => void api.downloadJava(21).then(() => java.refetch())}
                  >
                    <Coffee className="h-4 w-4" />
                    {t("onboarding.javaDownload")}
                  </Button>
                </div>
              ) : (
                <div className="flex flex-wrap gap-2">
                  {(java.data ?? []).map((item) => (
                    <Badge key={item.path} variant="outline" className="gap-1.5 py-1">
                      <Check className="h-3 w-3 text-primary" />
                      Java {item.major}
                      <span className="text-muted-foreground">· {item.vendor}</span>
                    </Badge>
                  ))}
                </div>
              )}

              <p className="text-[11px] text-muted-foreground">
                {t("onboarding.javaHint")}
              </p>
            </div>
          ) : null}

          {step === 3 ? (
            <div className="space-y-5">
              <div className="space-y-1.5">
                <h1 className="text-2xl font-extrabold tracking-tight">
                  {t("onboarding.instanceTitle")}
                </h1>
                <p className="text-sm text-muted-foreground">
                  {t("onboarding.instanceDesc")}
                </p>
              </div>

              <div className="space-y-2">
                <Label>{t("instances.nameLabel")}</Label>
                <Input
                  value={instanceName}
                  onChange={(event) => setInstanceName(event.target.value)}
                  placeholder={t("onboarding.instanceNamePlaceholder")}
                  maxLength={64}
                />
              </div>
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label>{t("instances.versionLabel")}</Label>
                  <Select value={gameVersion} onValueChange={setGameVersion}>
                    <SelectTrigger>
                      <SelectValue placeholder={t("instances.versionPlaceholder")} />
                    </SelectTrigger>
                    <SelectContent className="max-h-64">
                      {versions.map((version) => (
                        <SelectItem key={version.id} value={version.id}>
                          {version.id}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="space-y-2">
                  <Label>{t("instances.loaderLabel")}</Label>
                  <Select value={loaderKind} onValueChange={setLoaderKind}>
                    <SelectTrigger>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="vanilla">{loaderLabel("vanilla")}</SelectItem>
                      <SelectItem value="fabric">{loaderLabel("fabric")}</SelectItem>
                      <SelectItem value="quilt">{loaderLabel("quilt")}</SelectItem>
                      <SelectItem value="forge">{loaderLabel("forge")}</SelectItem>
                      <SelectItem value="neoforge">{loaderLabel("neoforge")}</SelectItem>
                    </SelectContent>
                  </Select>
                </div>
              </div>
              <p className="text-[11px] text-muted-foreground">
                {t("onboarding.instanceHint")}
              </p>
            </div>
          ) : null}

          <div className="flex items-center justify-between gap-3 border-t border-outline-variant/60 pt-5">
            <Button
              variant="ghost"
              size="sm"
              disabled={step === 0 || busy}
              onClick={() => setStep((current) => Math.max(0, current - 1))}
            >
              {t("common.back")}
            </Button>
            <div className="flex items-center gap-2">
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => void finish(false)}
              >
                {t("onboarding.skip")}
              </Button>
              {step < STEPS - 1 ? (
                <Button
                  onClick={() => setStep((current) => Math.min(STEPS - 1, current + 1))}
                >
                  {t("common.next")}
                  <ArrowRight className="h-4 w-4" />
                </Button>
              ) : (
                <Button loading={busy} onClick={() => void finish(true)}>
                  {t("onboarding.start")}
                  <ArrowRight className="h-4 w-4" />
                </Button>
              )}
            </div>
          </div>
        </CardContent>
      </Card>

      <MicrosoftLoginDialog open={msOpen} onOpenChange={setMsOpen} />
    </div>
  );
}

import { lazy, Suspense, useEffect, useRef } from "react";
import { Navigate, Route, Routes, useLocation, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useQueryClient } from "@tanstack/react-query";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { AlertTriangle, Loader2 } from "lucide-react";
import { toast } from "sonner";
import { AppShell } from "@/components/layout/AppShell";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { api, isTauri } from "@/lib/api";
import { localizeFinishedMessage } from "@/lib/backendText";
import { errorText } from "@/lib/errors";
import { onEvent } from "@/lib/events";
import i18n from "@/i18n";
import { applyAppearance, useAppStore } from "@/stores/app";
import { useDownloadsStore } from "@/stores/downloads";
import { useGameStore } from "@/stores/game";

const Home = lazy(() => import("@/pages/Home"));
const Instances = lazy(() => import("@/pages/Instances"));
const InstanceDetail = lazy(() => import("@/pages/InstanceDetail"));
const Browse = lazy(() => import("@/pages/Browse"));
const Favorites = lazy(() => import("@/pages/Favorites"));
const Library = lazy(() => import("@/pages/Library"));
const ProjectPage = lazy(() => import("@/pages/ProjectPage"));
const Accounts = lazy(() => import("@/pages/Accounts"));
const Settings = lazy(() => import("@/pages/Settings"));
const Onboarding = lazy(() => import("@/pages/Onboarding"));

function Splash() {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-4 bg-background">
      <img src="/logo.svg" alt="Lunex" className="h-16 w-16" />
      <div className="flex items-center gap-2 text-sm text-muted-foreground">
        <Loader2 className="h-4 w-4 animate-spin text-primary" />
        {i18n.t("common.loading")}
      </div>
    </div>
  );
}

function BootError({ message }: { message: string }) {
  const { t } = useTranslation();
  const init = useAppStore((state) => state.init);
  return (
    <div className="flex h-full items-center justify-center bg-background p-6">
      <Card className="w-full max-w-lg">
        <CardContent className="flex flex-col items-center gap-4 p-8 text-center">
          <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-destructive/10 text-destructive">
            <AlertTriangle className="h-6 w-6" />
          </div>
          <div className="space-y-2">
            <h1 className="text-lg font-semibold">{t("errors.generic")}</h1>
            <p className="break-words text-sm text-muted-foreground">
              {errorText(t, message)}
            </p>
            {!isTauri() ? (
              <p className="rounded-lg bg-muted p-3 text-left font-mono text-xs text-muted-foreground">
                npm run tauri:dev
              </p>
            ) : null}
          </div>
          <Button onClick={() => void init()}>{t("common.retry")}</Button>
        </CardContent>
      </Card>
    </div>
  );
}

export default function App() {
  const navigate = useNavigate();
  const location = useLocation();
  const queryClient = useQueryClient();
  const ready = useAppStore((state) => state.ready);
  const error = useAppStore((state) => state.error);
  const settings = useAppStore((state) => state.settings);
  const init = useAppStore((state) => state.init);
  const startPageApplied = useRef(false);
  const updateChecked = useRef(false);

  useEffect(() => {
    void init();
  }, [init]);



  useEffect(() => {
    if (!ready) return;
    let inner = 0;
    const outer = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() => {
        document.documentElement.classList.add("appearance-ready");
      });
    });
    return () => {
      cancelAnimationFrame(outer);
      cancelAnimationFrame(inner);
    };
  }, [ready]);

  useEffect(() => {
    if (!ready || !settings?.onboarded || startPageApplied.current) return;
    startPageApplied.current = true;
    if (location.pathname !== "/") return;
    if (settings.startPage === "instances") navigate("/instances", { replace: true });
    else if (settings.startPage === "browse") navigate("/browse", { replace: true });
  }, [ready, settings, location.pathname, navigate]);

  useEffect(() => {
    applyAppearance(settings);
  }, [settings]);

  useEffect(() => {
    if (
      !ready ||
      !isTauri() ||
      !settings?.onboarded ||
      !settings.autoUpdateLauncher ||
      updateChecked.current
    ) {
      return;
    }
    updateChecked.current = true;
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const info = await api.checkAppUpdate();
          if (!info.available) return;
          toast(i18n.t("settings.updateAvailable"), {
            description: info.version ?? undefined,
            duration: 20_000,
            action: {
              label: i18n.t("settings.installUpdate"),
              onClick: () => {
                void (async () => {
                  try {
                    await api.installAppUpdate();
                    await relaunch();
                  } catch {
                    toast.error(i18n.t("settings.updateError"));
                  }
                })();
              },
            },
          });
        } catch {
        }
      })();
    }, 8_000);
    return () => window.clearTimeout(timer);
  }, [ready, settings?.onboarded, settings?.autoUpdateLauncher]);

  useEffect(() => {
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!media) return;
    const onChange = () => applyAppearance(useAppStore.getState().settings);
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    if (!ready || !isTauri()) return;
    let cancelled = false;
    const unsubs: UnlistenFn[] = [];

    function handleDeepLink(urls: string[]) {
      const raw = urls[urls.length - 1];
      if (!raw) return;
      try {
        const url = new URL(raw);
        const path = `/${url.hostname}${url.pathname}`.replace(/\/+/g, "/");
        if (path.startsWith("/browse/") || path.startsWith("/instances/")) {
          navigate(path);
        } else if (path.startsWith("/accounts")) {
          navigate("/accounts");
        } else if (path.startsWith("/settings")) {
          navigate("/settings");
        }
      } catch {
      }
    }

    async function setup() {
      const registrations = await Promise.all([
        onEvent("download:progress", (progress) =>
          useDownloadsStore.getState().upsert(progress),
        ),
        onEvent("download:finished", (finished) => {
          useDownloadsStore.getState().complete(finished);
          if (finished.success) {
            toast.success(i18n.t("downloads.done"));
          } else if (!finished.cancelled) {
            toast.error(
              localizeFinishedMessage(i18n.t, finished.message) ||
                i18n.t("downloads.failed"),
            );
          }
        }),
        onEvent("task:progress", (task) =>
          useDownloadsStore.getState().setTask(task),
        ),
        onEvent("game:started", (event) => {
          useGameStore.getState().started(event);
          toast.success(i18n.t("game.running"));
        }),
        onEvent("game:log", (event) => useGameStore.getState().appendLog(event)),
        onEvent("game:stopped", (event) => {
          useGameStore.getState().stopped(event);
          void useAppStore.getState().refreshInstances();
          if (useAppStore.getState().settings?.openOnGameExit) {
            void invoke("restore_launcher_window").catch(() => undefined);
          }
        }),
        onEvent("game:crash", (event) => {
          useGameStore.getState().setCrash(event);
          toast.error(i18n.t("game.crashed"));
        }),
        onEvent("instances:changed", () => {
          void useAppStore.getState().refreshInstances();
          void queryClient.invalidateQueries({ queryKey: ["instances"] });
        }),
        onEvent("settings:changed", () => {
          void useAppStore.getState().refreshSettings();
        }),
        onEvent("auth:device-result", (event) => {
          if (!event.ok) return;
          void useAppStore.getState().refreshAccounts();
          void useAppStore.getState().refreshSettings();
          toast.success(i18n.t("accounts.loginSuccess"));
        }),
        onEvent("mods:changed", (instanceId) => {
          void queryClient.invalidateQueries({ queryKey: ["mods", instanceId] });
          void queryClient.invalidateQueries({ queryKey: ["packs", instanceId] });
        }),
        onEvent("deep-link:url", handleDeepLink),
        onEvent("single-instance:args", () => undefined),
      ]);
      if (cancelled) {
        registrations.forEach((unlisten) => unlisten());
      } else {
        unsubs.push(...registrations);
      }
    }

    void setup().catch(() => {
    });

    void api
      .gameStatus()
      .then((status) => useGameStore.getState().setStatus(status))
      .catch(() => undefined);

    return () => {
      cancelled = true;
      unsubs.forEach((unlisten) => unlisten());
    };
  }, [ready, navigate, queryClient]);

  if (!ready) return <Splash />;
  if (error && !settings) return <BootError message={error} />;

  if (settings && !settings.onboarded) {
    return (
      <Suspense fallback={<Splash />}>
        <Onboarding />
      </Suspense>
    );
  }

  return (
    <Suspense fallback={<Splash />}>
      <Routes>
        <Route element={<AppShell />}>
          <Route index element={<Home />} />
          <Route path="instances" element={<Instances />} />
          <Route path="instances/:id" element={<InstanceDetail />} />
          <Route path="browse" element={<Browse />} />
          <Route path="favorites" element={<Favorites />} />
          <Route path="library" element={<Library />} />
          <Route path="browse/:source/:projectId" element={<ProjectPage />} />
          <Route path="accounts" element={<Accounts />} />
          <Route path="settings" element={<Settings />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Route>
      </Routes>
    </Suspense>
  );
}

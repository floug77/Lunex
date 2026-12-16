import { useEffect, useRef, useState } from "react";
import { Outlet, useLocation, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { FileDown } from "lucide-react";
import { toast } from "sonner";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import { CommandPalette } from "./CommandPalette";
import { DownloadsPanel } from "./DownloadsPanel";
import { MediaWidget } from "./MediaWidget";
import { DropDialog } from "./DropDialog";
import { isTauri } from "@/lib/api";
import { api } from "@/lib/api";
import { beginLayoutGlide, cancelLayoutGlide } from "@/lib/layoutMotion";
import { toastError } from "@/lib/errors";
import { useAppStore } from "@/stores/app";
import { useDownloadsStore } from "@/stores/downloads";

export function AppShell() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const location = useLocation();
  const mainRef = useRef<HTMLElement>(null);
  const [dragging, setDragging] = useState(false);
  const [dropped, setDropped] = useState<string[]>([]);
  const [dropOpen, setDropOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const settings = useAppStore((state) => state.settings);

  useEffect(() => {
    const onResize = () => beginLayoutGlide();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  useEffect(() => () => cancelLayoutGlide(), []);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((value) => !value);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    const skipReset = sessionStorage.getItem("lunex:skip-scroll-reset");
    if (skipReset) {
      sessionStorage.removeItem("lunex:skip-scroll-reset");
      return;
    }
    mainRef.current?.scrollTo({ top: 0 });
  }, [location.pathname]);

  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: UnlistenFn | undefined;
    let cancelled = false;

    async function install(paths: string[]) {
      const store = useAppStore.getState();
      for (const path of paths) {
        try {
          const result = await api.installModpackFile(path);
          store.patchInstance(result.instance);
          store.setSelectedInstance(result.instance.id);
          await store.refreshInstances();
          toast.success(t("browse.project.modpackCreated"));
          navigate(`/instances/${result.instance.id}`);
        } catch (error) {
          toastError(t, error);
        }
      }
    }

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setDragging(true);
          return;
        }
        if (payload.type === "leave") {
          setDragging(false);
          return;
        }
        if (payload.type === "drop") {
          setDragging(false);
          const paths = payload.paths.filter(Boolean);
          if (paths.length === 0) return;
          const modpacks = paths.filter((path) => /\.mrpack$/i.test(path));
          const rest = paths.filter((path) => !/\.mrpack$/i.test(path));
          if (modpacks.length > 0) void install(modpacks);
          if (rest.length > 0) {
            setDropped(rest);
            setDropOpen(true);
          }
        }
      })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [navigate, t]);

  const tasks = useDownloadsStore((state) => state.tasks);
  const dropTask = useDownloadsStore((state) => state.dropTask);
  useEffect(() => {
    const timers: number[] = [];
    Object.values(tasks).forEach((task) => {
      if (task.progress >= 1) {
        timers.push(window.setTimeout(() => dropTask(task.id), 2500));
      }
    });
    return () => timers.forEach((timer) => window.clearTimeout(timer));
  }, [tasks, dropTask]);

  return (
    <div className="flex h-full min-h-0 bg-background">
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar />
        <main ref={mainRef} className="min-h-0 flex-1 overflow-y-auto scrollbar-none">
          <div key={location.pathname} className="md3-page min-h-full">
            <Outlet />
          </div>
        </main>
      </div>
      <DownloadsPanel />
      {settings?.musicWidgetPosition === "corner" ? <MediaWidget /> : null}
      <DropDialog open={dropOpen} files={dropped} onOpenChange={setDropOpen} />
      <CommandPalette open={paletteOpen} onOpenChange={setPaletteOpen} />

      {dragging ? (
        <div className="md3-fade pointer-events-none fixed inset-0 z-[90] flex items-center justify-center border-4 border-primary/40 bg-primary/10 backdrop-blur-[1px]">
          <div className="flex flex-col items-center gap-3 rounded-[28px] bg-card px-8 py-6 shadow-2xl">
            <span className="flex h-14 w-14 items-center justify-center rounded-full bg-primary-container text-primary-on-container">
              <FileDown className="h-7 w-7" />
            </span>
            <p className="text-sm font-bold">{t("detail.mods.add")}</p>
            <p className="text-xs font-medium text-muted-foreground">.jar · .zip · .mrpack</p>
          </div>
        </div>
      ) : null}
    </div>
  );
}

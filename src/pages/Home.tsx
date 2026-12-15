import { useMemo, useState } from "react";
import type { ReactNode } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import type { LucideIcon } from "lucide-react";
import {
  ArrowRight,
  Boxes,
  Check,
  ChevronDown,
  Clock3,
  FolderOpen,
  Play,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Square,
  UserRound,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { InstanceIcon } from "@/components/common/InstanceIcon";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { formatPlaytime, loaderLabel, relativeTime } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import { useGameStore } from "@/stores/game";
import type { Instance } from "@/types";

const RECENT_CARD = {
  card: "bg-secondary-container text-secondary-on-container",
  icon: "bg-primary text-primary-foreground",
};

export default function Home() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const instances = useAppStore((state) => state.instances);
  const accounts = useAppStore((state) => state.accounts);
  const settings = useAppStore((state) => state.settings);
  const system = useAppStore((state) => state.system);
  const selectedId = useAppStore((state) => state.selectedInstanceId);
  const setSelected = useAppStore((state) => state.setSelectedInstance);
  const running = useGameStore((state) => state.running);
  const runningId = useGameStore((state) => state.instanceId);
  const [launching, setLaunching] = useState(false);
  const [checking, setChecking] = useState(false);

  const selected =
    instances.find((item) => item.id === selectedId) ?? instances[0] ?? null;
  const activeAccount =
    accounts.find((item) => item.id === settings?.activeAccount) ?? null;
  const isRunningHere = running && runningId === selected?.id;

  const totalPlaytime = useMemo(
    () => instances.reduce((sum, item) => sum + (item.playTimeSecs || 0), 0),
    [instances],
  );

  const recent = instances.slice(0, 6);

  async function play(instanceId: string, safeMode = false) {
    if (launching) return;
    setLaunching(true);
    try {
      setSelected(instanceId);
      await api.launchInstance(instanceId, undefined, safeMode);
    } catch (error) {
      toastError(t, error);
    } finally {
      setLaunching(false);
    }
  }

  async function stop() {
    try {
      await api.stopGame();
    } catch (error) {
      toastError(t, error);
    }
  }

  async function openGameFolder() {
    const dir = system?.dataDir;
    if (!dir) return;
    try {
      await api.openPath(dir);
    } catch (error) {
      toastError(t, error);
    }
  }

  async function checkUpdates() {
    if (!selected) {
      navigate("/instances");
      return;
    }
    if (checking) return;
    setChecking(true);
    try {
      const result = await api.checkModUpdates(selected.id);
      if (result.updates.length === 0) {
        toast.success(t("detail.mods.noUpdates"));
      } else {
        toast.info(`${t("detail.mods.updatesFound")}: ${result.updates.length}`, {
          action: {
            label: t("common.details"),
            onClick: () => navigate(`/instances/${selected.id}?tab=mods`),
          },
        });
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setChecking(false);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-6 px-6 pb-10 pt-5">
      {selected ? (
        <section className="md3-rise relative flex items-center gap-6 overflow-hidden rounded-[32px] bg-primary-container p-6 text-primary-on-container sm:p-8 lg:p-9">
          <div className="min-w-0 flex-1">
            <p className="text-[13px] font-extrabold">{t("home.continue")}</p>
            <h1 className="mt-1.5 break-words text-4xl font-extrabold leading-[1.05] tracking-tight sm:text-5xl">
              {selected.name}
            </h1>

            <div className="mt-4 flex flex-wrap items-center gap-2">
              <span className="hero-chip">{loaderLabel(selected.loader.type)}</span>
              <span className="hero-chip">Minecraft {selected.gameVersion}</span>
              <span className="hero-chip">
                {t("home.ramChip", {
                  ram: Math.round(selected.settings.memoryMaxMb / 1024),
                })}
              </span>
            </div>

            <p className="mt-3 text-sm font-semibold opacity-75">
              {t("home.heroMeta", {
                last: selected.lastPlayed
                  ? relativeTime(selected.lastPlayed)
                  : t("common.never"),
                playtime: formatPlaytime(selected.playTimeSecs),
              })}
            </p>

            <div className="mt-6 flex flex-wrap items-center gap-3">
              {isRunningHere ? (
                <Button
                  size="lg"
                  className="h-14 rounded-full px-7 text-base"
                  variant="destructive"
                  onClick={() => void stop()}
                >
                  <Square className="h-5 w-5 fill-current" />
                  {t("home.stop")}
                </Button>
              ) : (
                <div className="flex items-center">
                  <Button
                    size="lg"
                    className="h-14 rounded-r-none pl-6 pr-5 text-base"
                    loading={launching}
                    disabled={!activeAccount || running}
                    onClick={() => selected && void play(selected.id)}
                  >
                    <Play className="h-5 w-5 fill-current" />
                    {t("home.play")}
                  </Button>
                  <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                      <Button
                        size="lg"
                        variant="default"
                        className="h-14 rounded-l-none border-l border-primary-foreground/25 pl-3 pr-4"
                        disabled={!activeAccount || running || launching}
                        aria-label={t("home.selectInstance")}
                      >
                        <ChevronDown className="h-5 w-5" />
                      </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="start" className="w-72">
                      <DropdownMenuLabel>{t("home.selectInstance")}</DropdownMenuLabel>
                      {instances.map((instance) => (
                        <DropdownMenuItem
                          key={instance.id}
                          onSelect={() => setSelected(instance.id)}
                          className="gap-2"
                        >
                          <InstanceIcon
                            instance={instance}
                            className="h-8 w-8 rounded-full bg-primary/10 text-xs font-extrabold text-primary"
                            fallback={initialOf(instance.name)}
                          />
                          <span className="min-w-0 flex-1 leading-tight">
                            <span className="block truncate text-sm font-semibold">
                              {instance.name}
                            </span>
                            <span className="block truncate text-[11px] text-muted-foreground">
                              {loaderLabel(instance.loader.type)} ·{" "}
                              {instance.gameVersion}
                            </span>
                          </span>
                          {instance.id === selected.id ? (
                            <Check className="ml-auto h-4 w-4 shrink-0 text-primary" />
                          ) : null}
                        </DropdownMenuItem>
                      ))}
                      <DropdownMenuSeparator />
                      <DropdownMenuItem
                        onSelect={() => void play(selected.id, true)}
                        disabled={!activeAccount || running || launching}
                        className="gap-2"
                      >
                        <ShieldCheck className="h-4 w-4 shrink-0" />
                        <span className="min-w-0 flex-1 leading-tight">
                          <span className="block truncate text-sm font-semibold">
                            {t("home.safeLaunch")}
                          </span>
                          <span className="block truncate text-[11px] text-muted-foreground">
                            {t("home.safeLaunchHint")}
                          </span>
                        </span>
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </div>
              )}

              <Button
                asChild
                size="lg"
                variant="ghost"
                className="hero-soft h-14 px-6 text-base font-extrabold text-primary-on-container"
              >
                <Link to={`/instances/${selected.id}`}>
                  {t("home.openInstance")}
                </Link>
              </Button>
            </div>

            {!activeAccount ? (
              <p className="mt-3 text-sm font-semibold opacity-75">
                {t("home.needAccount")} ·{" "}
                <Link
                  to="/accounts"
                  className="underline underline-offset-2 hover:opacity-80"
                >
                  {t("home.stepAccount")}
                </Link>
              </p>
            ) : running && !isRunningHere ? (
              <p className="mt-3 text-sm font-semibold opacity-75">
                {t("game.alreadyRunning")}
              </p>
            ) : null}
          </div>

          <div className="relative hidden h-56 w-56 shrink-0 lg:block">
            <InstanceIcon
              instance={selected}
              className="md3-blob-slow absolute right-1 top-1 h-48 w-48 -rotate-6 rounded-full bg-primary text-7xl font-extrabold text-primary-foreground"
              fallback={initialOf(selected.name)}
            />
            <div className="md3-blob absolute left-0 top-2 h-14 w-14 rotate-12 rounded-[20px] bg-background/70" />
            <div className="md3-blob absolute bottom-0 right-0 h-20 w-20 rounded-full bg-secondary-container" />
          </div>
        </section>
      ) : (
        <section className="md3-rise relative overflow-hidden rounded-[32px] bg-primary-container p-8 text-primary-on-container sm:p-10">
          <div className="relative z-10 max-w-xl">
            <p className="text-[13px] font-extrabold">{t("home.noInstances")}</p>
            <h1 className="mt-2 text-4xl font-extrabold leading-tight tracking-tight">
              {t("home.noInstancesDesc")}
            </h1>
            <Button
              size="lg"
              className="mt-6 h-14 px-7 text-base"
              onClick={() => navigate("/instances?create=1")}
            >
              <Plus className="h-5 w-5" />
              {t("home.createFirst")}
            </Button>
          </div>
          <div className="pointer-events-none absolute -bottom-16 -right-10 h-64 w-64 rounded-full bg-primary/25" />
          <div className="pointer-events-none absolute right-24 top-8 h-16 w-16 rotate-12 rounded-[22px] bg-background/50" />
        </section>
      )}

      {recent.length > 0 ? (
        <section className="space-y-4">
          <div className="flex items-end justify-between gap-3 px-1">
            <h2 className="text-xl font-extrabold tracking-tight sm:text-2xl">
              {t("home.recent")}
            </h2>
            <Link
              to="/instances"
              className="text-sm font-extrabold text-primary hover:underline"
            >
              {t("home.allInstances")}
            </Link>
          </div>
          <div className="md3-stagger grid gap-3 md:grid-cols-2 xl:grid-cols-3">
            {recent.map((instance) => (
              <RecentCard
                key={instance.id}
                instance={instance}
                running={running && runningId === instance.id}
                onPlay={() => void play(instance.id)}
                onStop={() => void stop()}
              />
            ))}
          </div>
        </section>
      ) : null}

      <div className="grid gap-4 lg:grid-cols-[1.6fr_1fr]">
        <section className="rounded-[32px] bg-card p-6 sm:p-7">
          <h2 className="text-xl font-extrabold tracking-tight">
            {t("home.overview")}
          </h2>
          <p className="mt-1 text-sm font-medium text-muted-foreground">
            {t("home.overviewDesc")}
          </p>

          <div className="mt-5 grid gap-3 sm:grid-cols-3">
            <StatTile
              icon={Boxes}
              value={instances.length}
              label={t("home.stats.instances")}
            />
            <StatTile
              icon={Clock3}
              value={formatPlaytime(totalPlaytime)}
              label={t("home.stats.playtime")}
            />
            <StatTile
              icon={UserRound}
              value={accounts.length}
              label={t("home.stats.accounts")}
            />
          </div>

          {!activeAccount || instances.length === 0 ? (
            <div className="mt-5 rounded-3xl bg-surface-high p-4">
              <div className="flex items-baseline justify-between gap-3">
                <p className="text-sm font-extrabold">{t("home.quickStart")}</p>
                <p className="text-[11px] font-semibold text-muted-foreground">
                  {t("home.quickStartDesc")}
                </p>
              </div>
              <div className="mt-3 grid gap-2 sm:grid-cols-3">
                <Step
                  done={!!activeAccount}
                  index={1}
                  title={t("home.stepAccount")}
                  description={t("home.stepAccountDesc")}
                  onClick={() => navigate("/accounts")}
                />
                <Step
                  done={instances.length > 0}
                  index={2}
                  title={t("home.stepInstance")}
                  description={t("home.stepInstanceDesc")}
                  onClick={() => navigate("/instances?create=1")}
                />
                <Step
                  done={false}
                  index={3}
                  title={t("home.stepPlay")}
                  description={t("home.stepPlayDesc")}
                  onClick={() => undefined}
                />
              </div>
            </div>
          ) : null}
        </section>

        <aside className="flex flex-col gap-3">
          <QuickAction
            icon={Search}
            title={t("home.findMod")}
            onClick={() => navigate("/browse")}
          />
          <QuickAction
            icon={FolderOpen}
            title={t("home.gameFolder")}
            onClick={() => void openGameFolder()}
          />
          <QuickAction
            icon={RefreshCw}
            title={t("home.modUpdates")}
            busy={checking}
            onClick={() => void checkUpdates()}
          />
        </aside>
      </div>
    </div>
  );
}

function initialOf(name: string): string {
  const value = name.trim();
  return value ? value.charAt(0).toUpperCase() : "?";
}

function RecentCard({
  instance,
  running,
  onPlay,
  onStop,
}: {
  instance: Instance;
  running: boolean;
  onPlay: () => void;
  onStop: () => void;
}) {
  const { t } = useTranslation();

  return (
    <div
      className={cn(
        "flex items-center gap-3 rounded-[28px] p-3 pr-4 transition-[transform,box-shadow,background-color] duration-300 ease-out hover:-translate-y-0.5 hover:shadow-[0_12px_30px_-16px_rgb(16_24_16_/_0.42)]",
        RECENT_CARD.card,
      )}
    >
      <Link
        to={`/instances/${instance.id}`}
        className="flex min-w-0 flex-1 items-center gap-3"
      >
        <InstanceIcon
          instance={instance}
          className={cn(
            "h-12 w-12 rounded-full text-lg font-extrabold",
            RECENT_CARD.icon,
          )}
          fallback={initialOf(instance.name)}
        />
        <span className="min-w-0 flex-1 leading-tight">
          <span className="block truncate text-[15px] font-extrabold">
            {instance.name}
          </span>
          <span className="mt-0.5 block truncate text-xs font-semibold opacity-70">
            {loaderLabel(instance.loader.type)} · {instance.gameVersion}
          </span>
        </span>
      </Link>

      {running ? (
        <button
          type="button"
          onClick={onStop}
          aria-label={t("common.stop")}
          className="flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-primary text-primary-foreground transition-transform duration-300 ease-out hover:scale-[1.04]"
        >
          <Square className="h-4 w-4 fill-current" />
        </button>
      ) : (
        <button
          type="button"
          onClick={onPlay}
          aria-label={t("common.play")}
          className="flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-primary text-primary-foreground transition-transform duration-300 ease-out hover:scale-[1.04]"
        >
          <Play className="h-4 w-4 fill-current" />
        </button>
      )}
    </div>
  );
}

function StatTile({
  icon: Icon,
  value,
  label,
}: {
  icon: LucideIcon;
  value: ReactNode;
  label: string;
}) {
  return (
    <div className="rounded-3xl bg-surface-high p-4">
      <div className="flex items-center gap-2 text-muted-foreground">
        <Icon className="h-4 w-4" />
        <span className="text-[11px] font-extrabold uppercase tracking-wide">
          {label}
        </span>
      </div>
      <p className="mt-2 truncate text-2xl font-extrabold leading-tight">{value}</p>
    </div>
  );
}

function QuickAction({
  icon: Icon,
  title,
  onClick,
  busy,
}: {
  icon: LucideIcon;
  title: string;
  onClick: () => void;
  busy?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={busy}
      className="group flex flex-1 items-center gap-3 rounded-[24px] bg-card px-5 py-4 text-left transition-colors hover:bg-surface-high disabled:opacity-60"
    >
      <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-primary-container text-primary-on-container">
        {busy ? (
          <RefreshCw className="h-5 w-5 animate-spin" />
        ) : (
          <Icon className="h-5 w-5" />
        )}
      </span>
      <span className="text-[15px] font-extrabold">{title}</span>
      <ArrowRight className="ml-auto h-4 w-4 text-muted-foreground transition-transform duration-300 ease-out group-hover:translate-x-1" />
    </button>
  );
}

function Step({
  done,
  index,
  title,
  description,
  onClick,
}: {
  done: boolean;
  index: number;
  title: string;
  description: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex items-start gap-2 rounded-2xl bg-card/70 p-3 text-left transition-colors hover:bg-surface-highest"
    >
      <span
        className={
          done
            ? "flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-primary text-primary-foreground"
            : "flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-outline-variant text-xs font-bold text-muted-foreground"
        }
      >
        {done ? <Check className="h-3.5 w-3.5" /> : index}
      </span>
      <span className="min-w-0">
        <span className="block text-[13px] font-bold leading-tight">{title}</span>
        <span className="mt-0.5 block text-[11px] font-medium text-muted-foreground">
          {description}
        </span>
      </span>
    </button>
  );
}

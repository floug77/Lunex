import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Check,
  ChevronDown,
  Music2,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Slider } from "@/components/ui/slider";
import { api } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import { useMediaStore } from "@/stores/media";

function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function MediaWidget() {
  const { t } = useTranslation();
  const settings = useAppStore((state) => state.settings);
  const subscribe = useMediaStore((state) => state.subscribe);
  const snapshot = useMediaStore((state) => state.snapshot);
  const art = useMediaStore((state) => state.art);
  const receivedAt = useMediaStore((state) => state.receivedAt);

  const [now, setNow] = useState(0);
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    subscribe();
  }, [subscribe]);

  const [volumeOverride, setVolumeOverride] = useState<number | null>(null);
  const committedRef = useRef<number | null>(null);
  useEffect(() => {
    if (
      committedRef.current !== null &&
      Math.abs(snapshot.volume - committedRef.current) < 0.02
    ) {
      committedRef.current = null;
      setVolumeOverride(null);
    }
  }, [snapshot.volume]);

  const [seekOverride, setSeekOverride] = useState<number | null>(null);
  const seekTargetRef = useRef<number | null>(null);

  useEffect(() => {
    const target = seekTargetRef.current;
    if (target === null) return;
    if (Math.abs(snapshot.positionMs - target) < 1500) {
      seekTargetRef.current = null;
      setSeekOverride(null);
    }
  }, [snapshot.positionMs]);

  useEffect(() => {
    seekTargetRef.current = null;
    setSeekOverride(null);
  }, [snapshot.artVersion]);

  if (
    !settings?.musicIntegration ||
    settings.musicWidgetPosition === "off" ||
    !snapshot.active
  ) {
    return null;
  }

  const corner = settings.musicWidgetPosition === "corner";
  const volume = volumeOverride ?? snapshot.volume;
  const muted = snapshot.muted || volume <= 0;

  const livePosition =
    snapshot.playing && receivedAt > 0
      ? Math.min(
          snapshot.positionMs + Math.max(0, now - receivedAt),
          snapshot.durationMs || Infinity,
        )
      : snapshot.positionMs;
  const positionMs = seekOverride ?? livePosition;
  const duration = Math.max(snapshot.durationMs, 1);
  const progress =
    snapshot.durationMs > 0
      ? Math.min(100, Math.round((positionMs / snapshot.durationMs) * 100))
      : 0;
  const seekable = snapshot.canSeek && snapshot.durationMs > 0;

  function seekTo(target: number) {
    const value = Math.max(0, Math.min(Math.round(target), duration));
    seekTargetRef.current = value;
    setSeekOverride(value);
    void api.mediaSeek(value).catch(() => undefined);
    window.setTimeout(() => {
      if (seekTargetRef.current === value) {
        seekTargetRef.current = null;
        setSeekOverride(null);
      }
    }, 2500);
  }

  const trackTitle = snapshot.title || snapshot.app || t("media.idle");
  const trackArtist = snapshot.artist || snapshot.album;

  const sessionPicker =
    snapshot.sessions.length > 1 ? (
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            title={t("media.session")}
            aria-label={t("media.session")}
            className="flex max-w-[128px] shrink-0 items-center gap-1 rounded-full bg-surface-high px-2 py-1 text-[10px] font-bold text-muted-foreground transition-colors hover:text-foreground"
          >
            <Music2 className="h-3 w-3 shrink-0" />
            <span className="truncate">{snapshot.app}</span>
            <ChevronDown className="h-3 w-3 shrink-0" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-56">
          {snapshot.sessions.map((session) => (
            <DropdownMenuItem
              key={session.id}
              onSelect={() => void api.mediaSelectSession(session.id).catch(() => undefined)}
            >
              <span className="min-w-0 flex-1 truncate">{session.app}</span>
              {session.playing ? (
                <span className="text-[10px] font-semibold text-primary">
                  {t("media.playing")}
                </span>
              ) : null}
              {session.active ? <Check className="h-3.5 w-3.5 shrink-0" /> : null}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    ) : null;

  const controls = (
    <>
      <button
        type="button"
        disabled={!snapshot.canPrev}
        onClick={() => void api.mediaControl("previous").catch(() => undefined)}
        title={t("media.previous")}
        aria-label={t("media.previous")}
        className="rounded-full p-1.5 text-muted-foreground transition-colors hover:bg-surface-high hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
      >
        <SkipBack className="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        disabled={!snapshot.canToggle}
        onClick={() => void api.mediaControl("toggle").catch(() => undefined)}
        title={snapshot.playing ? t("media.pause") : t("media.play")}
        aria-label={snapshot.playing ? t("media.pause") : t("media.play")}
        className={cn(
          "flex items-center justify-center rounded-full bg-primary text-primary-foreground transition-[transform,background-color,opacity] duration-200 ease-out active:scale-95 active:duration-100 disabled:pointer-events-none disabled:opacity-40",
          corner ? "h-7 w-7" : "h-8 w-8",
        )}
      >
        {snapshot.playing ? (
          <Pause className="h-3.5 w-3.5" strokeWidth={2.4} />
        ) : (
          <Play className="h-3.5 w-3.5 translate-x-px" strokeWidth={2.4} />
        )}
      </button>
      <button
        type="button"
        disabled={!snapshot.canNext}
        onClick={() => void api.mediaControl("next").catch(() => undefined)}
        title={t("media.next")}
        aria-label={t("media.next")}
        className="rounded-full p-1.5 text-muted-foreground transition-colors hover:bg-surface-high hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
      >
        <SkipForward className="h-3.5 w-3.5" />
      </button>
    </>
  );

  const volumeRow = (
    <>
      <button
        type="button"
        onClick={() =>
          void api.mediaSetMuted(!snapshot.muted).catch(() => undefined)
        }
        title={muted ? t("media.unmute") : t("media.mute")}
        aria-label={muted ? t("media.unmute") : t("media.mute")}
        className="rounded-full p-1 text-muted-foreground transition-colors hover:bg-surface-high hover:text-foreground"
      >
        {muted ? (
          <VolumeX className="h-3.5 w-3.5" />
        ) : (
          <Volume2 className="h-3.5 w-3.5" />
        )}
      </button>
      <Slider
        size="sm"
        value={[Math.round(volume * 100)]}
        min={0}
        max={100}
        step={1}
        aria-label={t("media.volume")}
        title={snapshot.appVolume ? t("media.appVolume") : t("media.volume")}
        className="w-12"
        onValueChange={(value) => setVolumeOverride((value[0] ?? 0) / 100)}
        onValueCommit={(value) => {
          committedRef.current = (value[0] ?? 0) / 100;
          void api.mediaSetVolume(committedRef.current).catch(() => undefined);
        }}
      />
    </>
  );

  if (corner) {
    return (
      <aside className="md3-rise fixed right-4 bottom-4 z-30 rounded-2xl bg-card p-1.5">
        <div className="flex items-center gap-1.5">
          {art && snapshot.hasThumbnail ? (
            <img
              src={art}
              alt=""
              title={snapshot.album || trackTitle}
              className="h-8 w-8 shrink-0 rounded-xl object-cover"
            />
          ) : (
            <span
              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-surface-high text-muted-foreground"
              title={snapshot.album || trackTitle}
            >
              <Music2 className="h-4 w-4" />
            </span>
          )}
          <div className="min-w-0 flex-1">
            <p
              className="truncate text-[11px] font-bold leading-tight"
              title={trackTitle}
            >
              {trackTitle}
            </p>
            <p
              className="truncate text-[10px] font-semibold leading-tight text-muted-foreground"
              title={trackArtist}
            >
              {trackArtist || "\u00A0"}
            </p>
          </div>
          {sessionPicker}
          <div className="flex shrink-0 items-center gap-0.5">{controls}</div>
          <div className="flex shrink-0 items-center gap-1">{volumeRow}</div>
        </div>
        {seekable ? (
          <Slider
            size="sm"
            className="mt-1"
            value={[Math.min(positionMs, duration)]}
            min={0}
            max={duration}
            step={1000}
            aria-label={t("media.seek")}
            title={t("media.seek")}
            onValueChange={(value) => setSeekOverride(value[0] ?? 0)}
            onValueCommit={(value) => seekTo(value[0] ?? 0)}
          />
        ) : (
          <div className="mt-1 h-[3px] overflow-hidden rounded-full bg-surface-high">
            <div
              className="h-full rounded-full bg-primary/80"
              style={{ width: `${progress}%` }}
            />
          </div>
        )}
      </aside>
    );
  }

  return (
    <div className="md3-rise w-full rounded-2xl bg-card p-3">
      <div className="flex items-center gap-2.5">
        {art && snapshot.hasThumbnail ? (
          <img
            src={art}
            alt=""
            title={snapshot.album || trackTitle}
            className="h-9 w-9 shrink-0 rounded-xl object-cover"
          />
        ) : (
          <span
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-surface-high text-muted-foreground"
            title={snapshot.album || trackTitle}
          >
            <Music2 className="h-4 w-4" />
          </span>
        )}
        <div className="min-w-0 flex-1">
          <p
            className="truncate text-xs font-bold leading-tight"
            title={trackTitle}
          >
            {trackTitle}
          </p>
          <p
            className="truncate text-[10px] font-semibold leading-tight text-muted-foreground"
            title={trackArtist}
          >
            {trackArtist || "\u00A0"}
          </p>
        </div>
        {sessionPicker}
      </div>
      {seekable ? (
        <div className="mt-2">
          <Slider
            size="sm"
            value={[Math.min(positionMs, duration)]}
            min={0}
            max={duration}
            step={1000}
            aria-label={t("media.seek")}
            title={t("media.seek")}
            onValueChange={(value) => setSeekOverride(value[0] ?? 0)}
            onValueCommit={(value) => seekTo(value[0] ?? 0)}
          />
          <div className="mt-1 flex items-center justify-between text-[10px] font-semibold tabular-nums text-muted-foreground">
            <span>{formatClock(positionMs)}</span>
            <span>{formatClock(snapshot.durationMs)}</span>
          </div>
        </div>
      ) : (
        <div className="mt-2 h-[3px] overflow-hidden rounded-full bg-surface-high">
          <div
            className="h-full rounded-full bg-primary/80"
            style={{ width: `${progress}%` }}
          />
        </div>
      )}
      <div className="mt-2 flex items-center justify-between">
        <div className="flex items-center gap-0.5">{controls}</div>
        <div className="flex items-center gap-1">{volumeRow}</div>
      </div>
    </div>
  );
}

import { Fragment, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { Link, useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import type { LucideIcon } from "lucide-react";
import {
  Copy,
  FolderOpen,
  GripVertical,
  Info,
  MoreHorizontal,
  Package,
  Pencil,
  Play,
  Settings2,
  Square,
  Trash2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { InstanceIcon } from "@/components/common/InstanceIcon";
import { formatBytes, formatPlaytime, loaderLabel, relativeTime } from "@/lib/format";
import { cn } from "@/lib/utils";
import type { Instance } from "@/types";

interface InstanceCardProps {
  instance: Instance;
  running?: boolean;
  compact?: boolean;
  showDragHandle?: boolean;
  sizeBytes?: number;
  onPlay: (instance: Instance) => void;
  onStop?: () => void;
  onCopy?: (instance: Instance) => void;
  onRename?: (instance: Instance) => void;
  onDelete?: (instance: Instance) => void;
  onOpenFolder?: (instance: Instance) => void;
  onExport?: (instance: Instance) => void;
  onOpen?: () => void;
  className?: string;
}

interface CardAction {
  key: string;
  label: string;
  icon: LucideIcon;
  run: () => void;
  destructive?: boolean;
}

export function InstanceCard({
  instance,
  running,
  compact,
  showDragHandle,
  sizeBytes,
  onPlay,
  onStop,
  onCopy,
  onRename,
  onDelete,
  onOpenFolder,
  onExport,
  onOpen,
  className,
}: InstanceCardProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);

  const openDetails = onOpen ?? (() => navigate(`/instances/${instance.id}`));

  const actions: CardAction[] = [
    running
      ? {
          key: "stop",
          label: t("common.stop"),
          icon: Square,
          run: () => onStop?.(),
        }
      : {
          key: "play",
          label: t("common.play"),
          icon: Play,
          run: () => onPlay(instance),
        },
    { key: "open", label: t("common.details"), icon: Info, run: openDetails },
    {
      key: "settings",
      label: t("common.settings"),
      icon: Settings2,
      run: () => navigate(`/instances/${instance.id}?tab=settings`),
    },
    ...(onOpenFolder
      ? [
          {
            key: "folder",
            label: t("common.openFolder"),
            icon: FolderOpen,
            run: () => onOpenFolder(instance),
          },
        ]
      : []),
    ...(onCopy
      ? [
          {
            key: "copy",
            label: t("instances.card.copy"),
            icon: Copy,
            run: () => onCopy(instance),
          },
        ]
      : []),
    ...(onRename
      ? [
          {
            key: "rename",
            label: t("common.rename"),
            icon: Pencil,
            run: () => onRename(instance),
          },
        ]
      : []),
    ...(onExport
      ? [
          {
            key: "export",
            label: t("instances.card.export"),
            icon: Package,
            run: () => onExport(instance),
          },
        ]
      : []),
    ...(onDelete
      ? [
          {
            key: "delete",
            label: t("common.delete"),
            icon: Trash2,
            run: () => onDelete(instance),
            destructive: true,
          },
        ]
      : []),
  ];

  function openContextMenu(x: number, y: number) {
    const width = 232;
    const height = actions.length * 40 + 24;
    setMenu({
      x: Math.max(8, Math.min(x, window.innerWidth - width - 8)),
      y: Math.max(8, Math.min(y, window.innerHeight - height - 8)),
    });
  }

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setMenu(null);
    };
    window.addEventListener("resize", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu]);

  const contextMenu = menu
    ? createPortal(
        <div
          className="fixed inset-0 z-[110]"
          onMouseDown={() => setMenu(null)}
          onContextMenu={(event) => {
            event.preventDefault();
            setMenu(null);
          }}
        >
          <div
            role="menu"
            className="absolute w-56 overflow-hidden rounded-2xl bg-popover p-1.5 shadow-[0_18px_48px_-16px_rgb(16_24_16_/_0.45)] ring-1 ring-outline-variant/60"
            style={{ left: menu.x, top: menu.y }}
            onMouseDown={(event) => event.stopPropagation()}
          >
            {actions.map((action) => (
              <Fragment key={action.key}>
                {action.destructive ? (
                  <div className="my-1 h-px bg-outline-variant/60" />
                ) : null}
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenu(null);
                    action.run();
                  }}
                  className={cn(
                    "flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-left text-sm font-semibold transition-colors",
                    action.destructive
                      ? "text-destructive hover:bg-destructive/10"
                      : "text-foreground hover:bg-surface-high",
                  )}
                >
                  <action.icon className="h-4 w-4 shrink-0" />
                  <span className="truncate">{action.label}</span>
                </button>
              </Fragment>
            ))}
          </div>
        </div>,
        document.body,
      )
    : null;

  const menuButton = (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="icon-sm" className="opacity-70">
          <MoreHorizontal className="h-4 w-4" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-52">
        {actions.map((action) => (
          <Fragment key={action.key}>
            {action.destructive ? <DropdownMenuSeparator /> : null}
            <DropdownMenuItem
              destructive={action.destructive}
              onSelect={() => action.run()}
            >
              <action.icon />
              {action.label}
            </DropdownMenuItem>
          </Fragment>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );

  if (compact) {
    return (
      <div
        className={cn(
          "group flex items-center gap-2.5 rounded-[20px] bg-card p-2.5 hover:bg-surface-high",
          className,
        )}
        onContextMenu={(event) => {
          event.preventDefault();
          openContextMenu(event.clientX, event.clientY);
        }}
      >
        {showDragHandle ? (
          <GripVertical
            className="h-4 w-4 shrink-0 cursor-grab text-muted-foreground/60"
            aria-hidden
          />
        ) : null}
        <InstanceIcon instance={instance} className="h-10 w-10" />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <Link
              to={`/instances/${instance.id}`}
              className="truncate text-sm font-extrabold leading-tight hover:text-primary"
            >
              {instance.name}
            </Link>
            <Badge variant="secondary" className="shrink-0 px-2 py-0 text-[10px]">
              {instance.gameVersion}
            </Badge>
            <Badge
              variant="outline"
              className="hidden shrink-0 px-2 py-0 text-[10px] sm:inline-flex"
            >
              {loaderLabel(instance.loader.type)}
            </Badge>
            {instance.group ? (
              <Badge
                variant="outline"
                className="hidden shrink-0 px-2 py-0 text-[10px] md:inline-flex"
              >
                {instance.group}
              </Badge>
            ) : null}
          </div>
          <p className="truncate text-[11px] text-muted-foreground">
            {t("detail.playtime")}: {formatPlaytime(instance.playTimeSecs)} ·{" "}
            {instance.lastPlayed
              ? relativeTime(instance.lastPlayed)
              : t("common.never")}
            {sizeBytes ? ` · ${formatBytes(sizeBytes)}` : ""}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          {running ? (
            <Button
              size="sm"
              variant="outline"
              className="border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive"
              onClick={onStop}
            >
              <Square className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">{t("common.stop")}</span>
            </Button>
          ) : (
            <Button size="sm" onClick={() => onPlay(instance)}>
              <Play className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">{t("common.play")}</span>
            </Button>
          )}
          <Button
            size="sm"
            variant="outline"
            className="hidden md:inline-flex"
            onClick={openDetails}
          >
            {t("common.details")}
          </Button>
          {menuButton}
        </div>
        {contextMenu}
      </div>
    );
  }

  return (
    <div
      className={cn(
        "group md3-lift flex flex-col rounded-[28px] bg-card p-4 hover:bg-surface-high",
        className,
      )}
      onContextMenu={(event) => {
        event.preventDefault();
        openContextMenu(event.clientX, event.clientY);
      }}
    >
      <div className="flex items-start gap-3">
        {showDragHandle ? (
          <GripVertical
            className="mt-1 h-4 w-4 shrink-0 cursor-grab text-muted-foreground/60"
            aria-hidden
          />
        ) : null}
        <InstanceIcon instance={instance} className="h-12 w-12" />
        <div className="min-w-0 flex-1">
          <Link
            to={`/instances/${instance.id}`}
            className="block truncate text-[15px] font-extrabold leading-tight hover:text-primary"
          >
            {instance.name}
          </Link>
          <div className="mt-1 flex flex-wrap items-center gap-1">
            <Badge variant="secondary" className="px-2 py-0 text-[10px]">
              {instance.gameVersion}
            </Badge>
            <Badge variant="outline" className="px-2 py-0 text-[10px]">
              {loaderLabel(instance.loader.type)}
            </Badge>
            {instance.group ? (
              <Badge variant="outline" className="px-2 py-0 text-[10px]">
                {instance.group}
              </Badge>
            ) : null}
          </div>
        </div>

        {menuButton}
      </div>

      <div className="mt-3 flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
        <span className="truncate">
          {t("detail.playtime")}: {formatPlaytime(instance.playTimeSecs)}
        </span>
        <span className="shrink-0">
          {sizeBytes ? `${formatBytes(sizeBytes)} · ` : ""}
          {instance.lastPlayed
            ? relativeTime(instance.lastPlayed)
            : t("common.never")}
        </span>
      </div>

      <div className="mt-3 flex items-center gap-2">
        {running ? (
          <Button
            size="sm"
            variant="outline"
            className="flex-1 border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive"
            onClick={onStop}
          >
            <Square className="h-3.5 w-3.5" />
            {t("common.stop")}
          </Button>
        ) : (
          <Button size="sm" className="flex-1" onClick={() => onPlay(instance)}>
            <Play className="h-3.5 w-3.5" />
            {t("common.play")}
          </Button>
        )}
        <Button size="sm" variant="outline" onClick={openDetails}>
          {t("common.details")}
        </Button>
      </div>
      {contextMenu}
    </div>
  );
}

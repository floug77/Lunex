import type { ReactNode } from "react";
import { Boxes } from "lucide-react";
import { useImageSrc } from "@/lib/useImage";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app";
import type { Instance } from "@/types";

function isAbsolute(path: string) {
  return /^[a-zA-Z]:[\\/]/.test(path) || path.startsWith("/") || path.startsWith("\\\\");
}

interface InstanceIconProps {
  instance: Pick<Instance, "id" | "icon" | "name" | "gameVersion">;
  className?: string;
  iconClassName?: string;
  fallback?: ReactNode;
}

export function InstanceIcon({
  instance,
  className,
  iconClassName,
  fallback,
}: InstanceIconProps) {
  const dataDir = useAppStore((state) => state.system?.dataDir ?? null);
  const iconPath = instance.icon
    ? isAbsolute(instance.icon)
      ? instance.icon
      : dataDir
        ? `${dataDir}/instances/${instance.id}/${instance.icon}`
        : null
    : null;
  const src = useImageSrc(iconPath);

  return (
    <div
      className={cn(
        "flex shrink-0 items-center justify-center overflow-hidden rounded-2xl bg-primary-container text-primary-on-container",
        className,
      )}
    >
      {src ? (
        <img src={src} alt={instance.name} className="h-full w-full object-cover" />
      ) : fallback ? (
        fallback
      ) : (
        <Boxes className={cn("h-5 w-5", iconClassName)} />
      )}
    </div>
  );
}

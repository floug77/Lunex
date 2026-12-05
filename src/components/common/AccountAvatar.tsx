import { useEffect, useState, type CSSProperties } from "react";
import { cn } from "@/lib/utils";
import { useImageSrc } from "@/lib/useImage";
import { useAppStore } from "@/stores/app";
import type { AccountRecord } from "@/types";

export function accountSkinUrl(account: AccountRecord): string | null {
  if (account.kind !== "microsoft") return null;
  return `https://crafatar.com/avatars/${account.uuid}?overlay&size=96`;
}

export function offlineSkinFileName(account: AccountRecord): string {
  return `${account.id.replace(/:/g, "_")}.png`;
}

export function offlineSkinPath(account: AccountRecord): string | null {
  const dataDir =
    useAppStore.getState().settings?.dataDir ?? useAppStore.getState().system?.dataDir;
  if (!dataDir) return null;
  return `${dataDir.replace(/[\\/]+$/, "")}/skins/${offlineSkinFileName(account)}`;
}

function useFaceStyle(skinFace: string | null): CSSProperties | null {
  const [style, setStyle] = useState<CSSProperties | null>(null);
  useEffect(() => {
    if (!skinFace) {
      setStyle(null);
      return;
    }
    const image = new Image();
    image.onload = () => {
      const face = 8;
      setStyle({
        backgroundImage: `url(${skinFace})`,
        backgroundSize: `${(image.naturalWidth / face) * 100}% ${(image.naturalHeight / face) * 100}%`,
        backgroundPosition: `${(face / (image.naturalWidth - face)) * 100}% ${((face / (image.naturalHeight - face)) * 100).toFixed(3)}%`,
        imageRendering: "pixelated",
      });
    };
    image.src = skinFace;
    return () => {
      image.onload = null;
    };
  }, [skinFace]);
  return style;
}

interface AccountAvatarProps {
  account: AccountRecord | null;
  className?: string;
  fallbackClassName?: string;
}

export function AccountAvatar({ account, className, fallbackClassName }: AccountAvatarProps) {
  const [failed, setFailed] = useState(false);
  const dataDir = useAppStore((state) => state.settings?.dataDir ?? state.system?.dataDir);
  const skinPath =
    account && dataDir
      ? `${dataDir.replace(/[\\/]+$/, "")}/skins/${offlineSkinFileName(account)}`
      : null;
  const skinFace = useImageSrc(skinPath);
  const faceStyle = useFaceStyle(skinFace);
  const msUrl = account ? accountSkinUrl(account) : null;

  return (
    <span
      className={cn(
        "relative flex h-9 w-9 shrink-0 overflow-hidden rounded-lg bg-surface-high",
        className,
      )}
    >
      {faceStyle ? (
        <span className="h-full w-full" style={faceStyle} title={account?.username ?? ""} />
      ) : msUrl && !failed ? (
        <img
          src={msUrl}
          alt={account?.username ?? ""}
          className="h-full w-full object-cover"
          onError={() => setFailed(true)}
        />
      ) : (
        <span
          className={cn(
            "flex h-full w-full items-center justify-center bg-primary/12 text-sm font-semibold text-primary uppercase",
            fallbackClassName,
          )}
        >
          {account ? account.username.slice(0, 2) : "?"}
        </span>
      )}
    </span>
  );
}

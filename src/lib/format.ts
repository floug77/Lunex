import i18n from "@/i18n";

function uiLanguage(): "ru" | "en" {
  const language = String(i18n.resolvedLanguage || i18n.language || "en").toLowerCase();
  return language.startsWith("ru") ? "ru" : "en";
}

function uiLocale(): string {
  return uiLanguage() === "ru" ? "ru-RU" : "en-US";
}

function tr(key: string, options?: Record<string, unknown>): string {
  return String(i18n.t(key, options));
}

function dateFromValue(value: number | string): Date {
  return typeof value === "number"
    ? new Date(value < 10_000_000_000 ? value * 1000 : value)
    : new Date(value);
}

const BYTE_UNITS = [
  "format.unit.byte",
  "format.unit.kb",
  "format.unit.mb",
  "format.unit.gb",
  "format.unit.tb",
] as const;

export function formatBytes(bytes: number, digits = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return `0 ${tr(BYTE_UNITS[0])}`;
  }
  const index = Math.min(
    BYTE_UNITS.length - 1,
    Math.floor(Math.log(bytes) / Math.log(1024)),
  );
  const value = bytes / Math.pow(1024, index);
  const formatted = new Intl.NumberFormat(uiLocale(), {
    minimumFractionDigits: index === 0 ? 0 : digits,
    maximumFractionDigits: index === 0 ? 0 : digits,
  }).format(value);
  return `${formatted} ${tr(BYTE_UNITS[index])}`;
}

export function formatNumber(value: number): string {
  return new Intl.NumberFormat(uiLocale()).format(Math.round(value || 0));
}

export function formatCompact(value: number): string {
  if (!Number.isFinite(value)) return "0";
  return new Intl.NumberFormat(uiLocale(), {
    notation: "compact",
    maximumFractionDigits: 1,
  }).format(value);
}

export function formatSpeed(bytesPerSecond: number): string {
  return tr("format.speed", { value: formatBytes(bytesPerSecond) });
}

export function formatPlaytime(seconds: number): string {
  if (!seconds || seconds < 60) {
    return tr("format.playtime.seconds", { value: Math.round(seconds || 0) });
  }
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours >= 24) {
    const days = Math.floor(hours / 24);
    return tr("format.playtime.days", { days, hours: hours % 24 });
  }
  if (hours > 0) {
    return tr("format.playtime.hours", { hours, minutes });
  }
  return tr("format.playtime.minutes", { minutes });
}

export function formatDate(value?: number | string | null): string {
  if (!value) return "—";
  const date = dateFromValue(value);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleDateString(uiLocale(), {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}

export function formatDateTime(value?: number | string | null): string {
  if (!value) return "—";
  const date = dateFromValue(value);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleString(uiLocale(), {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function relativeTime(value?: number | string | null): string {
  if (!value) return "—";
  const date = dateFromValue(value);
  const diff = Date.now() - date.getTime();
  if (Number.isNaN(diff)) return "—";
  const minutes = Math.floor(diff / 60_000);
  if (minutes < 1) return tr("format.relative.justNow");
  if (minutes < 60) return tr("format.relative.minutes", { value: minutes });
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return tr("format.relative.hours", { value: hours });
  const days = Math.floor(hours / 24);
  if (days < 30) return tr("format.relative.days", { value: days });
  return formatDate(value);
}

export function loaderLabel(kind: string): string {
  switch (kind) {
    case "fabric":
      return "Fabric";
    case "quilt":
      return "Quilt";
    case "forge":
      return "Forge";
    case "neoforge":
      return "NeoForge";
    case "vanilla":
    case "":
      return "Vanilla";
    default:
      return kind;
  }
}

export function projectTypeLabel(type: string): string {
  switch (type) {
    case "mod":
    case "modpack":
    case "resourcepack":
    case "shader":
    case "datapack":
      return tr(`browse.type.${type}`);
    default:
      return type;
  }
}

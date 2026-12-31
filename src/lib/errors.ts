import type { TFunction } from "i18next";
import { toast } from "sonner";
import { splitError } from "./utils";
import { hasCyrillic, localizeGenericMessage } from "./backendText";

export interface ParsedError {
  code: string;
  message: string;
}

export function parseError(error: unknown): ParsedError {
  if (typeof error === "string") {
    return splitError(error);
  }
  if (error instanceof Error) {
    const code = (error as { code?: unknown }).code;
    if (typeof code === "string" && code.trim()) {
      return { code: code.trim(), message: error.message };
    }
    return splitError(error.message);
  }
  if (error && typeof error === "object") {
    const record = error as { code?: unknown; message?: unknown };
    if (typeof record.code === "string" && record.code.trim()) {
      return {
        code: record.code.trim(),
        message:
          record.message == null ? "" : splitError(String(record.message)).message,
      };
    }
    if (record.message != null) {
      return splitError(String(record.message));
    }
  }
  return { code: "generic", message: String(error) };
}

export function serializeError(error: unknown): string {
  const parsed = parseError(error);
  if (parsed.code && parsed.code !== "generic") {
    return `${parsed.code}|${parsed.message}`;
  }
  return parsed.message;
}

export function errorText(t: TFunction, error: unknown): string {
  const parsed = parseError(error);
  if (parsed.code && parsed.code !== "generic") {
    const key = `errors.${parsed.code}`;
    const translated = t(key, { defaultValue: "" });
    if (translated) return translated;
  }
  if (parsed.message && !hasCyrillic(parsed.message)) {
    return parsed.message;
  }
  const mapped = localizeGenericMessage(t, parsed.message);
  if (mapped) return mapped;
  return t("errors.generic");
}

export function toastError(t: TFunction, error: unknown) {
  const text = errorText(t, error);
  toast.error(text);
  return text;
}

export function toastSuccess(message: string) {
  toast.success(message);
}

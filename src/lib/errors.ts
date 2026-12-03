import type { TFunction } from "i18next";
import { toast } from "sonner";
import { splitError } from "./utils";

export interface ParsedError {
  code: string;
  message: string;
}

export function parseError(error: unknown): ParsedError {
  if (typeof error === "string") {
    return splitError(error);
  }
  if (error instanceof Error) {
    return splitError(error.message);
  }
  if (error && typeof error === "object" && "message" in error) {
    return splitError(String((error as { message: unknown }).message));
  }
  return { code: "generic", message: String(error) };
}

export function errorText(t: TFunction, error: unknown): string {
  const parsed = parseError(error);
  const key = `errors.${parsed.code}`;
  const translated = t(key, { defaultValue: "" });
  return translated || parsed.message || t("errors.generic");
}

export function toastError(t: TFunction, error: unknown) {
  const text = errorText(t, error);
  toast.error(text);
  return text;
}

export function toastSuccess(message: string) {
  toast.success(message);
}

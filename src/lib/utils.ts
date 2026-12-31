import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value));
}

export function splitError(value: string): { code: string; message: string } {
  const index = value.indexOf("|");
  if (index > 0 && /^[a-z0-9_]+$/i.test(value.slice(0, index))) {
    return { code: value.slice(0, index), message: value.slice(index + 1) };
  }
  const bracket = value.match(/^\[([a-z0-9_]+)\]\s*([\s\S]*)$/i);
  if (bracket) {
    return { code: bracket[1], message: bracket[2] };
  }
  return { code: "generic", message: value };
}

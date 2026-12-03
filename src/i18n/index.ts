import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import ru from "./ru";
import en from "./en";

export const resources = {
  ru: { translation: ru },
  en: { translation: en },
} as const;

export type Language = keyof typeof resources;

function detectLanguage(): string {
  try {
    const stored = localStorage.getItem("lunex.language");
    if (stored && stored in resources) return stored;
  } catch {
  }
  if (typeof navigator !== "undefined") {
    const code = navigator.language.toLowerCase();
    if (code.startsWith("ru")) return "ru";
    if (code.startsWith("en")) return "en";
  }
  return "en";
}

void i18n.use(initReactI18next).init({
  resources,
  lng: detectLanguage(),
  fallbackLng: "en",
  supportedLngs: ["ru", "en"],
  interpolation: { escapeValue: false },
  returnNull: false,
});

i18n.on("languageChanged", (language) => {
  try {
    localStorage.setItem("lunex.language", language);
  } catch {
  }
  if (typeof document !== "undefined") {
    document.documentElement.lang = language;
  }
});

if (typeof document !== "undefined") {
  document.documentElement.lang = i18n.language;
}

export default i18n;

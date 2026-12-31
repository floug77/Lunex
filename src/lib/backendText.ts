import type { TFunction } from "i18next";
import { splitError } from "./utils";
import type { TaskProgress } from "@/types";

export function hasCyrillic(value: string): boolean {
  return /[А-Яа-яЁё]/.test(value);
}

function translateCode(t: TFunction, code: string): string | null {
  if (!code || code === "generic") return null;
  const translated = t(`errors.${code}`, { defaultValue: "" });
  return translated || null;
}

export function localizeDetail(t: TFunction, value: string | null | undefined): string {
  if (!value) return "—";
  const parsed = splitError(value);
  if (parsed.code !== "generic") {
    const translated = translateCode(t, parsed.code);
    if (translated) return translated;
  }
  if (!hasCyrillic(value)) return value;
  return localizeGenericMessage(t, value) ?? t("errors.generic");
}

export function localizeGenericMessage(t: TFunction, value: string): string | null {
  const text = value.trim();
  if (!text) return null;
  if (text === "Операция отменена пользователем") return t("errors.cancelled");
  if (text === "Обновлений нет") return t("errors.no_update");
  if (text === "Эта версия уже установлена") return t("errors.same_version");
  if (text.startsWith("Сервер не ответил вовремя")) return t("errors.http");
  if (text.startsWith("Сетевая ошибка")) return t("errors.http");
  if (text.startsWith("Не удалось подключиться к серверу")) return t("errors.http");
  if (text === "Сервер вернул другую версию") return t("errors.version_mismatch");
  if (text.startsWith("Некорректная версия лаунчера")) return t("errors.version");
  if (text.startsWith("Некорректный адрес обновлений")) return t("errors.releases");
  if (text.startsWith("Обновления недоступны")) return t("errors.releases");
  if (text.startsWith("Не удалось проверить обновления")) return t("errors.releases");
  if (text.startsWith("Не удалось получить список версий")) return t("errors.releases");
  if (text.startsWith("Не удалось прочитать список версий")) return t("errors.releases");
  if (text.startsWith("Некорректный адрес версии")) return t("errors.releases");
  if (text.startsWith("Версия недоступна")) return t("errors.no_version");
  if (text.startsWith("Не удалось проверить версию")) return t("errors.no_version");
  if (text.startsWith("Версия не найдена")) return t("errors.no_version");
  if (text.startsWith("Не удалось установить обновление")) return t("errors.generic");
  if (text.startsWith("Не удалось установить версию")) return t("errors.generic");
  if (text.startsWith("Некорректные данные изображения")) return t("errors.image");
  if (text === "Файл не найден") return t("errors.not_found");
  if (text === "Неизвестная ошибка загрузки") return t("errors.download_failed");
  if (text === "Некорректный путь к authlib-injector") return t("errors.path");
  if (text.startsWith("Ошибка разбора")) return t("errors.json");
  if (text.startsWith("Ошибка подготовки файла")) return t("errors.io");
  if (text.startsWith("Не удалось открыть браузер")) return t("errors.http");
  if (text.startsWith("Не удалось определить системные папки пользователя")) {
    return t("errors.io");
  }
  if (text.startsWith("Не удалось открыть проводник")) return t("errors.io");
  if (text.startsWith("Не удалось открыть Finder")) return t("errors.io");
  if (text.startsWith("Не удалось открыть файловый менеджер")) return t("errors.io");
  if (text === "Не удалось открыть файл" || text.startsWith("Не удалось открыть файл:")) {
    return t("errors.io");
  }
  if (text.startsWith("Не удалось открыть ссылку")) return t("errors.http");
  if (text.startsWith("Не удалось показать файл")) return t("errors.io");
  if (text === "Медиацентр недоступен") return t("errors.media_action");
  if (text === "Блокировка процесса игры повреждена") return t("errors.task");
  if (text === "Некорректный путь к моду") return t("errors.path");
  if (text.startsWith("Некорректный classpath")) return t("errors.spawn");
  if (text.startsWith("Некорректный адрес прокси")) return t("errors.generic");
  if (text.startsWith("Не удалось создать HTTP-клиент")) return t("errors.http");
  return null;
}

export function localizeJobLabel(t: TFunction, label: string): string {
  const text = label.trim();
  const exact: Record<string, string> = {
    "Индекс ресурсов": "downloads.label.assetIndex",
    "Ресурсы Minecraft": "downloads.label.assets",
    "Конфигурация логирования": "downloads.label.logging",
    "Клиент Minecraft": "downloads.label.client",
    "Библиотеки": "downloads.label.libraries",
    "Файлы модпака": "downloads.label.modpackFiles",
  };
  if (exact[text]) return t(exact[text]);
  const prefixes: Array<[string, string]> = [
    ["Установка ", "downloads.label.install"],
    ["Миграция ", "downloads.label.migration"],
    ["Обновление ", "downloads.label.update"],
  ];
  for (const [prefix, key] of prefixes) {
    if (text.startsWith(prefix)) {
      return t(key, { name: text.slice(prefix.length).trim() });
    }
  }
  if (hasCyrillic(text)) return t("downloads.title");
  return label;
}

export function localizeTaskTitle(t: TFunction, title: string): string {
  const text = title.trim();
  const exact: Record<string, string> = {
    "Перенос данных": "tasks.dataMove",
    "Применение скина": "tasks.applyingSkin",
    "Резервная копия миров": "tasks.worldBackup",
    "Починка сборки": "tasks.repair",
    "Моды производительности": "tasks.perfMods",
    "Получение информации о сборке": "tasks.javaInfo",
    "Распаковка архива": "tasks.javaUnpack",
  };
  if (exact[text]) return t(exact[text]);
  let match = text.match(/^Загрузка Java (\d+)$/);
  if (match) return t("tasks.javaDownload", { major: match[1] });
  match = text.match(/^Установка Java (\d+)$/);
  if (match) return t("tasks.javaInstall", { major: match[1] });
  match = text.match(/^Java (\d+) готова$/);
  if (match) return t("tasks.javaReady", { major: match[1] });
  if (hasCyrillic(text)) return t("downloads.title");
  return title;
}

export function localizeTaskMessage(t: TFunction, message: string): string {
  const text = message.trim();
  if (!text) return message;
  const exact: Record<string, string> = {
    "Копирование файлов...": "tasks.dataMoveCopy",
    "Копирование файлов…": "tasks.dataMoveCopy",
    "Создание папки...": "tasks.dataMoveMkdir",
    "Создание папки…": "tasks.dataMoveMkdir",
    "Готово": "tasks.done",
    "Архивируем сохранения…": "tasks.archivingWorlds",
    "Архивируем сохранения...": "tasks.archivingWorlds",
    "Проверка загрузчика": "tasks.checkingLoader",
    "Проверка клиента, библиотек и ресурсов": "tasks.checkingClient",
    "Получение информации о сборке": "tasks.javaInfo",
    "Распаковка архива": "tasks.javaUnpack",
    "Распаковка завершена": "tasks.javaUnpackDone",
    "Загрузка завершена": "tasks.javaDownloadDone",
    "Запуск установщика (это может занять несколько минут)": "tasks.loaderStarting",
    "Установка завершена": "tasks.loaderDone",
  };
  if (exact[text]) return t(exact[text]);
  let match = text.match(/^Сборка «(.+)»…?$/);
  if (match) return t("tasks.applyingSkinInstance", { name: match[1] });
  match = text.match(/^Установка (.+)…$/);
  if (match) return t("tasks.installingSlug", { slug: match[1] });
  match = text.match(/^Готово: установлено (\d+)$/);
  if (match) return t("tasks.perfModsDone", { count: Number(match[1]) });
  match = text.match(/^Распаковка: (\d+) из (\d+)$/);
  if (match) {
    return t("tasks.javaUnpackProgress", {
      current: Number(match[1]),
      total: Number(match[2]),
    });
  }
  match = text.match(/^Скачано (\d+) МБ$/);
  if (match) return t("tasks.javaDownloaded", { mb: Number(match[1]) });
  match = text.match(/^(\d+(?:[.,]\d+)?)\s*\/\s*(\d+(?:[.,]\d+)?)\s*МБ\s*·\s*(.+)$/);
  if (match) {
    return t("tasks.javaDownloadProgress", {
      done: match[1],
      total: match[2],
      speed: match[3],
    });
  }
  if (hasCyrillic(text)) return "";
  return message;
}

export function localizeTask(t: TFunction, task: TaskProgress): TaskProgress {
  return {
    ...task,
    title: localizeTaskTitle(t, task.title),
    message: localizeTaskMessage(t, task.message),
  };
}

export function localizeFinishedMessage(
  t: TFunction,
  message: string | null,
): string {
  if (!message) return "";
  const parsed = splitError(message);
  if (parsed.code !== "generic") {
    const translated = translateCode(t, parsed.code);
    if (translated) return translated;
  }
  const mapped = localizeGenericMessage(t, message);
  if (mapped) return mapped;
  if (hasCyrillic(message)) return t("errors.generic");
  return message;
}

export function localizeSkinLookupMessage(t: TFunction, message: string | null): string {
  if (!message) return "";
  const text = message.trim();
  if (text === "Профиль с таким ником не найден" || text === "Профиль не найден") {
    return t("accounts.skinNotFound");
  }
  if (text.startsWith("У игрока нет загруженного скина")) {
    return t("accounts.skinNoSkin");
  }
  if (hasCyrillic(text)) {
    return localizeGenericMessage(t, text) ?? t("errors.skin_lookup");
  }
  return message;
}

export function localizeSkinApplyMessage(t: TFunction, message: string | null): string {
  if (!message) return "";
  const text = message.trim();
  if (text === "нужен Fabric, Quilt, Forge или NeoForge") {
    return t("accounts.skinNeedsLoader");
  }
  if (text === "публикация в Lunex Skins отключена в настройках") {
    return t("accounts.lunexPublishDisabled");
  }
  const writeMatch = text.match(/^не удалось записать скин:\s*([\s\S]*)$/);
  if (writeMatch) {
    return t("accounts.skinWriteFailed", {
      detail: localizeDetail(t, writeMatch[1]),
    });
  }
  const cslMatch = text.match(/^CustomSkinLoader:\s*([\s\S]*)$/);
  if (cslMatch) {
    return t("accounts.cslMessage", {
      detail: localizeDetail(t, cslMatch[1]),
    });
  }
  const cslConfigMatch = text.match(
    /^Не удалось обновить конфиг CustomSkinLoader для «(.+?)»:\s*([\s\S]*)$/,
  );
  if (cslConfigMatch) {
    return t("accounts.cslConfigFailed", {
      name: cslConfigMatch[1],
      detail: localizeDetail(t, cslConfigMatch[2]),
    });
  }
  const parsed = splitError(text);
  if (parsed.code !== "generic") {
    const translated = translateCode(t, parsed.code);
    if (translated) return translated;
  }
  if (hasCyrillic(text)) {
    return localizeGenericMessage(t, text) ?? t("errors.skin_upload");
  }
  return message;
}

export function localizeLunexMessage(t: TFunction, message: string | null): string {
  if (!message) return "";
  const parsed = splitError(message);
  if (parsed.code !== "generic") {
    const translated = translateCode(t, parsed.code);
    if (translated) return translated;
  }
  if (hasCyrillic(message)) {
    return localizeGenericMessage(t, message) ?? t("errors.generic");
  }
  return message;
}

export function localizeServerError(t: TFunction, error: string | null): string {
  if (!error) return "";
  const text = error.trim();
  if (text === "Превышено время ожидания") return t("detail.servers.errorTimeout");
  if (text.startsWith("Не удалось подключиться")) return t("detail.servers.errorConnect");
  if (text.startsWith("Не удалось отправить запрос")) return t("detail.servers.errorSend");
  if (text.startsWith("Не удалось запросить статус")) return t("detail.servers.errorStatus");
  if (text === "Некорректный ответ сервера") return t("detail.servers.errorInvalid");
  if (text.startsWith("Ответ оборвался")) return t("detail.servers.errorDropped");
  if (text === "Неожиданный пакет статуса") return t("detail.servers.errorUnexpected");
  if (text === "Пустой ответ статуса") return t("detail.servers.errorEmpty");
  if (text === "Ответ статуса повреждён") return t("detail.servers.errorCorrupted");
  if (text.startsWith("Не удалось прочитать ответ")) return t("detail.servers.errorRead");
  if (text.startsWith("Не удалось прочитать пакет")) return t("detail.servers.errorRead");
  if (text === "Слишком длинный VarInt") return t("detail.servers.errorCorrupted");
  if (hasCyrillic(text)) return t("detail.servers.pingFailed");
  return error;
}

export function localizeIntegrityItem(t: TFunction, item: string): string {
  let match = item.match(/^(.+?) — файл отсутствует$/);
  if (match) return t("settings.integrityMissing", { name: match[1] });
  match = item.match(/^(.+?) — повреждён$/);
  if (match) return t("settings.integrityCorrupted", { name: match[1] });
  match = item.match(/^(.+?) — пустой файл$/);
  if (match) return t("settings.integrityEmpty", { name: match[1] });
  match = item.match(/^libraries\/(.+) — отсутствует$/);
  if (match) return t("settings.integrityLibraryMissing", { path: match[1] });
  if (hasCyrillic(item)) return t("errors.generic");
  return item;
}

export function localizeManualReason(t: TFunction, reason: string): string {
  const text = reason.trim();
  if (text.includes("подхватит его из папки «Загрузки»")) {
    return t("browse.project.manualReasonDownloads");
  }
  if (text.includes("перетащите .mrpack или .zip")) {
    return t("browse.project.manualReasonModpack");
  }
  if (text.startsWith("Автор запретил сторонние загрузки")) {
    return t("browse.project.manualReasonSimple");
  }
  if (hasCyrillic(text)) {
    return localizeGenericMessage(t, text) ?? t("errors.manual_download");
  }
  return reason;
}

function splitLabeled(text: string): { label: string; rest: string } | null {
  const index = text.indexOf(": ");
  if (index <= 0) return null;
  return { label: text.slice(0, index), rest: text.slice(index + 2) };
}

export function localizeSkipped(t: TFunction, value: string): string {
  const labeled = splitLabeled(value);
  if (!labeled) {
    return localizeDetail(t, value);
  }
  return `${labeled.label}: ${localizeDetail(t, labeled.rest)}`;
}

export function localizeWarning(t: TFunction, value: string): string {
  const text = value.trim();
  if (text === "Для проверки обновлений CurseForge добавьте API-ключ в настройках") {
    return t("detail.mods.warnCurseforgeKey");
  }
  if (text === "Это обновление нужно скачать вручную с сайта автора") {
    return t("detail.mods.manual");
  }
  if (text === "Слишком много зависимостей: оставшиеся не были проверены") {
    return t("detail.mods.warnTooManyDeps");
  }
  let match = text.match(/^Не удалось проверить совместимость через Modrinth:\s*([\s\S]*)$/);
  if (match) {
    return t("detail.mods.warnModrinthCompat", {
      detail: localizeDetail(t, match[1]),
    });
  }
  match = text.match(
    /^Не удалось проверить зависимости целевой сборки через Modrinth:\s*([\s\S]*)$/,
  );
  if (match) {
    return t("detail.mods.warnModrinthDeps", {
      detail: localizeDetail(t, match[1]),
    });
  }
  match = text.match(/^Не удалось удалить исходный мод (.+?):\s*([\s\S]*)$/);
  if (match) {
    return t("detail.mods.warnDeleteSource", {
      name: match[1],
      detail: localizeDetail(t, match[2]),
    });
  }
  match = text.match(/^(.+?):\s*некорректное имя файла\s*(.*)$/);
  if (match) {
    if (match[2]) {
      return t("detail.mods.warnInvalidFileNameDetail", {
        name: match[1],
        detail: match[2],
      });
    }
    return t("detail.mods.warnInvalidFileName", { name: match[1] });
  }
  const parsed = splitError(text);
  if (parsed.code !== "generic") {
    const translated = translateCode(t, parsed.code);
    if (translated) return translated;
  }
  const labeled = splitLabeled(text);
  if (labeled) {
    const inner = splitError(labeled.rest);
    if (inner.code !== "generic") {
      return `${labeled.label}: ${localizeDetail(t, labeled.rest)}`;
    }
  }
  if (hasCyrillic(text)) {
    return localizeGenericMessage(t, text) ?? t("errors.generic");
  }
  return value;
}

export function localizeLabeledMessage(t: TFunction, value: string): string {
  const labeled = splitLabeled(value);
  if (!labeled) return localizeWarning(t, value);
  return `${labeled.label}: ${localizeWarning(t, labeled.rest)}`;
}

export function localizeMigrationDetail(
  t: TFunction,
  reason: string,
  detail: string | null,
): string {
  if (!detail) return "—";
  if (reason === "lookup_failed" || reason === "install_failed") {
    return localizeDetail(t, detail);
  }
  if (hasCyrillic(detail)) {
    return localizeGenericMessage(t, detail) ?? detail;
  }
  return detail;
}

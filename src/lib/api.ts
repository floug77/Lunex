import { invoke } from "@tauri-apps/api/core";
import type {
  AccountRecord,
  Bootstrap,
  Cape,
  CrashReport,
  DeviceCodeInfo,
  DownloadStatus,
  FileEntry,
  GameStatus,
  GalleryPage,
  ImportCandidate,
  InstallOutcome,
  InstallResult,
  IntegrityReport,
  Instance,
  JavaInfo,
  LoaderVersion,
  LunexAccount,
  LunexAccountInfo,
  LunexEmailOutcome,
  LunexRegisterOutcome,
  MediaSnapshot,
  ModAnalysis,
  ModEntry,
  ModpackInfo,
  ModpackInstallResult,
  ModUpdate,
  PackEntry,
  ProjectDetail,
  ProjectVersion,
  SearchQuery,
  SearchResult,
  ServerEntry,
  ServerStatus,
  Settings,
  SkinData,
  SkinLookup,
  SystemInfo,
  UpdateCheckResult,
  UpdateInfo,
  VersionDetails,
  VersionManifest,
  WorldBackup,
  WorldEntry,
} from "@/types";

export function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error(
      "Lunex запущен вне Tauri. Запустите приложение через `npm run tauri:dev`.",
    );
  }
  return invoke<T>(command, args);
}

export const api = {

  bootstrap: () => call<Bootstrap>("bootstrap"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  getSystemInfo: () => call<SystemInfo>("get_system_info"),
  setDataDir: (newDir: string | null, moveData: boolean) =>
    call<Settings>("set_data_dir", { newDir, moveData }),
  openPath: (path: string) => call<void>("open_path", { path }),
  openUrl: (url: string) => call<void>("open_url", { url }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),
  readImage: (path: string) => call<string>("read_image", { path }),
  readTextFile: (path: string, maxLines?: number) =>
    call<string>("read_text_file", { path, maxLines }),
  saveTextFile: (destination: string, content: string) =>
    call<string>("save_text_file", { destination, content }),
  saveDataUrl: (destination: string, dataUrl: string) =>
    call<string>("save_data_url", { destination, dataUrl }),
  exportDiagnostics: (destination: string) =>
    call<string>("export_diagnostics", { destination }),
  clearCache: () => call<number>("clear_cache"),
  checkIntegrity: (instanceId?: string) =>
    call<IntegrityReport>("check_integrity", { instanceId }),
  checkAppUpdate: () => call<UpdateInfo>("check_app_update"),
  installAppUpdate: () => call<void>("install_app_update"),
  activeAccount: () => call<AccountRecord | null>("active_account"),

  listAccounts: () => call<AccountRecord[]>("list_accounts"),
  lunexRegister: (name: string, password: string, email?: string | null) =>
    call<LunexRegisterOutcome>("lunex_register", { name, password, email }),
  lunexLogin: (name: string, password: string) =>
    call<AccountRecord>("lunex_login", { name, password }),
  lunexGateStatus: () => call<LunexAccount | null>("lunex_gate_status"),
  lunexForgotPassword: (email: string) =>
    call<void>("lunex_forgot_password", { email }),
  lunexResendVerification: (accountId: string) =>
    call<void>("lunex_resend_verification", { accountId }),
  lunexSetEmail: (accountId: string, email: string) =>
    call<LunexEmailOutcome>("lunex_set_email", { accountId, email }),
  lunexLogout: (accountId: string) =>
    call<void>("lunex_logout", { accountId }),
  lunexAccountInfo: (accountId: string) =>
    call<LunexAccountInfo>("lunex_account_info", { accountId }),
  lunexRename: (accountId: string, name: string) =>
    call<AccountRecord>("lunex_rename", { accountId, name }),
  lunexDeleteAccount: (accountId: string, password: string) =>
    call<void>("lunex_delete_account", { accountId, password }),
  lunexSyncAccounts: () => call<AccountRecord[]>("lunex_sync_accounts"),
  lunexGallery: (cursor?: string | null) =>
    call<GalleryPage>("lunex_gallery", { cursor }),
  applyGallerySkin: (accountId: string, textureUrl: string, variant: string) =>
    call<SkinData>("apply_gallery_skin", { accountId, textureUrl, variant }),
  setActiveAccount: (accountId: string) =>
    call<void>("set_active_account", { accountId }),
  removeAccount: (accountId: string) =>
    call<string | null>("remove_account", { accountId }),
  msDeviceStart: (clientId?: string) =>
    call<DeviceCodeInfo>("ms_device_start", { clientId }),
  msBrowserLogin: (clientId?: string) =>
    call<AccountRecord>("ms_browser_login", { clientId }),
  refreshAccount: (accountId: string) =>
    call<AccountRecord>("refresh_account", { accountId }),
  getSkinData: (accountId: string) =>
    call<SkinData>("get_skin_data", { accountId }),
  uploadSkin: (accountId: string, filePath: string, variant: string) =>
    call<SkinData>("upload_skin", { accountId, filePath, variant }),
  setCape: (accountId: string, capeId: string | null) =>
    call<void>("set_cape", { accountId, capeId }),
  lookupSkin: (name: string) => call<SkinLookup>("lookup_skin", { name }),
  applySkinData: (accountId: string, dataUrl: string, variant: string) =>
    call<SkinData>("apply_skin_data", { accountId, dataUrl, variant }),
  keyringAvailable: () => call<boolean>("keyring_available"),

  listJava: () => call<JavaInfo[]>("list_java"),
  downloadJava: (major: number) => call<string>("download_java", { major }),

  cancelDownloads: () => call<void>("cancel_downloads"),
  cancelDownload: (jobId: string) => call<void>("cancel_download", { jobId }),
  downloadStatus: () => call<DownloadStatus>("download_status"),

  listInstances: () => call<Instance[]>("list_instances"),
  getInstance: (instanceId: string) => call<Instance>("get_instance", { instanceId }),
  createInstance: (payload: {
    name: string;
    gameVersion: string;
    loaderKind: string;
    loaderVersion: string;
    group?: string | null;
    iconPath?: string | null;
    memoryMaxMb?: number | null;
  }) => call<Instance>("create_instance", payload),
  updateInstance: (instance: Instance) =>
    call<Instance>("update_instance", { instance }),
  deleteInstance: (instanceId: string) =>
    call<void>("delete_instance", { instanceId }),
  copyInstance: (instanceId: string, newName: string) =>
    call<Instance>("copy_instance", { instanceId, newName }),
  renameInstance: (instanceId: string, newName: string) =>
    call<Instance>("rename_instance", { instanceId, newName }),
  openInstanceFolder: (instanceId: string) =>
    call<void>("open_instance_folder", { instanceId }),
  setInstanceIcon: (instanceId: string, sourcePath: string) =>
    call<Instance>("set_instance_icon", { instanceId, sourcePath }),
  setInstanceLoader: (payload: {
    instanceId: string;
    loaderKind: string;
    loaderVersion: string;
    gameVersion?: string | null;
  }) => call<Instance>("set_instance_loader", payload),
  listGroups: () => call<string[]>("list_groups"),
  addGroup: (name: string) => call<string[]>("add_group", { name }),
  removeGroup: (name: string) => call<string[]>("remove_group", { name }),
  renameGroup: (oldName: string, newName: string) =>
    call<string[]>("rename_group", { oldName, newName }),

  listMods: (instanceId: string) => call<ModEntry[]>("list_mods", { instanceId }),
  toggleMod: (instanceId: string, fileName: string, enabled: boolean) =>
    call<string>("toggle_mod", { instanceId, fileName, enabled }),
  deleteMod: (instanceId: string, fileName: string) =>
    call<void>("delete_mod", { instanceId, fileName }),
  addMods: (instanceId: string, files: string[]) =>
    call<string[]>("add_mods", { instanceId, files }),
  checkModUpdates: (instanceId: string) =>
    call<UpdateCheckResult>("check_mod_updates", { instanceId }),
  updateMod: (instanceId: string, update: ModUpdate) =>
    call<void>("update_mod", { instanceId, update }),
  updateAllMods: (instanceId: string) =>
    call<string[]>("update_all_mods", { instanceId }),
  listPacks: (instanceId: string, kind: string) =>
    call<PackEntry[]>("list_packs", { instanceId, kind }),
  togglePack: (instanceId: string, kind: string, fileName: string, enabled: boolean) =>
    call<string>("toggle_pack", { instanceId, kind, fileName, enabled }),
  deletePack: (instanceId: string, kind: string, fileName: string) =>
    call<void>("delete_pack", { instanceId, kind, fileName }),
  addPacks: (instanceId: string, kind: string, files: string[]) =>
    call<string[]>("add_packs", { instanceId, kind, files }),

  listWorlds: (instanceId: string) => call<WorldEntry[]>("list_worlds", { instanceId }),
  backupWorld: (instanceId: string, folder: string) =>
    call<string>("backup_world", { instanceId, folder }),
  deleteWorld: (instanceId: string, folder: string) =>
    call<void>("delete_world", { instanceId, folder }),
  listWorldBackups: (instanceId: string) =>
    call<WorldBackup[]>("list_world_backups", { instanceId }),
  restoreWorldBackup: (instanceId: string, fileName: string) =>
    call<number>("restore_world_backup", { instanceId, fileName }),
  deleteWorldBackup: (instanceId: string, fileName: string) =>
    call<void>("delete_world_backup", { instanceId, fileName }),
  analyzeMods: (instanceId: string) =>
    call<ModAnalysis>("analyze_mods", { instanceId }),
  recommendMemory: (instanceId?: string | null) =>
    call<number>("recommend_memory", { instanceId: instanceId ?? null }),

  listServers: (instanceId: string) =>
    call<ServerEntry[]>("list_servers", { instanceId }),
  saveServers: (instanceId: string, servers: ServerEntry[]) =>
    call<ServerEntry[]>("save_servers", { instanceId, servers }),
  upsertServer: (instanceId: string, server: ServerEntry, index?: number) =>
    call<ServerEntry[]>("upsert_server", { instanceId, server, index }),
  deleteServer: (instanceId: string, index: number) =>
    call<ServerEntry[]>("delete_server", { instanceId, index }),
  pingServer: (address: string) =>
    call<ServerStatus>("ping_server", { address }),

  listScreenshots: (instanceId: string) =>
    call<FileEntry[]>("list_screenshots", { instanceId }),
  listLogs: (instanceId: string) => call<FileEntry[]>("list_logs", { instanceId }),
  readLog: (instanceId: string, path: string) =>
    call<string>("read_log", { instanceId, path }),
  deleteLog: (instanceId: string, path: string) =>
    call<void>("delete_log", { instanceId, path }),
  uploadLog: (instanceId: string, path: string) =>
    call<string>("upload_log", { instanceId, path }),
  latestCrashReport: (instanceId: string) =>
    call<CrashReport>("latest_crash_report", { instanceId }),
  exportCrashReport: (instanceId: string, destination: string) =>
    call<string>("export_crash_report", { instanceId, destination }),
  scanOtherLaunchers: () =>
    call<ImportCandidate[]>("scan_other_launchers"),
  importOtherInstance: (candidateId: string, name?: string) =>
    call<Instance>("import_other_instance", { candidateId, name }),

  getVersionManifest: () => call<VersionManifest>("get_version_manifest"),
  getVersionDetails: (versionId: string) =>
    call<VersionDetails>("get_version_details", { versionId }),
  installGameVersion: (versionId: string, instanceId?: string) =>
    call<InstallResult>("install_game_version", { versionId, instanceId }),
  getLoaderVersions: (kind: string, gameVersion: string) =>
    call<LoaderVersion[]>("get_loader_versions", { kind, gameVersion }),
  launchInstance: (instanceId: string, quickJoin?: string) =>
    call<number>("launch_instance", { instanceId, quickJoin }),
  stopGame: () => call<void>("stop_game"),
  gameStatus: () => call<GameStatus>("game_status"),
  quickJoin: (instanceId: string, serverIndex?: number, address?: string) =>
    call<number>("quick_join", { instanceId, serverIndex, address }),
  installPerformanceMods: (instanceId: string) =>
    call<InstallOutcome>("install_performance_mods", { instanceId }),
  repairInstance: (instanceId: string) =>
    call<InstallResult>("repair_instance", { instanceId }),

  searchContent: (query: SearchQuery) =>
    call<SearchResult>("search_content", { query }),
  getProject: (source: string, projectId: string) =>
    call<ProjectDetail>("get_project", { source, projectId }),
  getProjectVersions: (payload: {
    source: string;
    projectId: string;
    gameVersion?: string | null;
    loader?: string | null;
    kind: string;
  }) => call<ProjectVersion[]>("get_project_versions", payload),
  installContent: (payload: {
    instanceId: string;
    source: string;
    projectId: string;
    versionId?: string | null;
    kind: string;
    world?: string | null;
  }) => call<InstallOutcome>("install_content", payload),
  installModpack: (payload: {
    source: string;
    projectId: string;
    versionId?: string | null;
    name?: string | null;
  }) => call<ModpackInstallResult>("install_modpack", payload),
  installModpackFile: (path: string, name?: string) =>
    call<ModpackInstallResult>("install_modpack_file", { path, name }),
  exportModpack: (instanceId: string, format: string, destination: string) =>
    call<string>("export_modpack", { instanceId, format, destination }),
  inspectModpack: (path: string) => call<ModpackInfo>("inspect_modpack", { path }),
  pickupDownloads: (payload: {
    instanceId: string;
    kind: string;
    expected?: string[];
    world?: string | null;
  }) => call<string[]>("pickup_downloads", payload),

  mediaStatus: () => call<MediaSnapshot>("media_status"),
  mediaControl: (action: "toggle" | "next" | "previous") =>
    call<void>("media_control", { action }),
  mediaSetVolume: (volume: number) => call<void>("media_set_volume", { volume }),
  mediaSetMuted: (muted: boolean) => call<void>("media_set_muted", { muted }),
  mediaSeek: (positionMs: number) => call<void>("media_seek", { positionMs }),
  mediaSelectSession: (sessionId: string | null) =>
    call<void>("media_select_session", { sessionId }),
  mediaRefresh: () => call<void>("media_refresh"),
};

export type Api = typeof api;

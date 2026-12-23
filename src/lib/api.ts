import { invoke } from "@tauri-apps/api/core";
import type {
  AccountRecord,
  BackupResult,
  Bootstrap,
  Cape,
  CrashReport,
  DeviceCodeInfo,
  DownloadStatus,
  FileEntry,
  GameOptions,
  GameStatus,
  GlobalUpdateReport,
  ImportCandidate,
  InstallOutcome,
  InstallResult,
  IntegrityReport,
  Instance,
  InstanceUsage,
  JavaInfo,
  LoaderVersion,
  MediaSnapshot,
  ModAnalysis,
  ModBackup,
  ModEntry,
  ModMigrationResult,
  ModUpdateHistoryEntry,
  ModUpdatePref,
  ModUpdateState,
  ModVersionEntry,
  ModpackInfo,
  ModpackInstallResult,
  ModUpdate,
  PackEntry,
  ProjectDetail,
  ProjectVersion,
  RuntimeJava,
  SearchQuery,
  SearchResult,
  ServerEntry,
  AppRelease,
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
  WorldDetails,
  WorldEdit,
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
  exportLauncherBackup: (destination: string) =>
    call<BackupResult>("export_launcher_backup", { destination }),
  importLauncherBackup: (source: string) =>
    call<void>("import_launcher_backup", { source }),
  clearCache: () => call<number>("clear_cache"),
  checkIntegrity: (instanceId?: string) =>
    call<IntegrityReport>("check_integrity", { instanceId }),
  checkAppUpdate: () => call<UpdateInfo>("check_app_update"),
  installAppUpdate: () => call<void>("install_app_update"),
  listAppReleases: () => call<AppRelease[]>("list_app_releases"),
  installAppVersion: (version: string) =>
    call<void>("install_app_version", { version }),
  activeAccount: () => call<AccountRecord | null>("active_account"),

  listAccounts: () => call<AccountRecord[]>("list_accounts"),
  createOfflineAccount: (username: string) =>
    call<AccountRecord>("create_offline_account", { username }),
  renameOfflineAccount: (accountId: string, username: string) =>
    call<AccountRecord>("rename_offline_account", { accountId, username }),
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
  listRuntimeJava: () => call<RuntimeJava[]>("list_runtime_java"),
  deleteRuntimeJava: (major: number) =>
    call<void>("delete_runtime_java", { major }),
  verifyRuntimeJava: (major: number) =>
    call<JavaInfo | null>("verify_runtime_java", { major }),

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
  instancesDiskUsage: () => call<InstanceUsage[]>("instances_disk_usage"),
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
  migrateMods: (
    sourceInstanceId: string,
    targetInstanceId: string,
    fileNames: string[],
    overwrite: boolean,
    deleteSource: boolean,
    installDependencies: boolean,
  ) =>
    call<ModMigrationResult>("migrate_mods", {
      sourceInstanceId,
      targetInstanceId,
      fileNames,
      overwrite,
      deleteSource,
      installDependencies,
    }),
  listModBackups: (instanceId: string) =>
    call<ModBackup[]>("list_mod_backups", { instanceId }),
  createModBackup: (instanceId: string) =>
    call<ModBackup>("create_mod_backup", { instanceId }),
  restoreModBackup: (instanceId: string, fileName: string) =>
    call<number>("restore_mod_backup", { instanceId, fileName }),
  deleteModBackup: (instanceId: string, fileName: string) =>
    call<void>("delete_mod_backup", { instanceId, fileName }),
  checkModUpdates: (instanceId: string) =>
    call<UpdateCheckResult>("check_mod_updates", { instanceId }),
  getModUpdateState: (instanceId: string) =>
    call<ModUpdateState>("get_mod_update_state", { instanceId }),
  setModUpdatePref: (instanceId: string, pref: ModUpdatePref) =>
    call<ModUpdateState>("set_mod_update_pref", { instanceId, pref }),
  listModVersions: (
    instanceId: string,
    projectId: string | null | undefined,
    fileName: string,
  ) =>
    call<ModVersionEntry[]>("list_mod_versions", {
      instanceId,
      projectId: projectId ?? null,
      fileName,
    }),
  rollbackModVersion: (
    instanceId: string,
    backupFileName: string,
    projectId: string | null | undefined,
    fileName: string,
  ) =>
    call<string>("rollback_mod_version", {
      instanceId,
      backupFileName,
      projectId: projectId ?? null,
      fileName,
    }),
  updateMod: (instanceId: string, update: ModUpdate) =>
    call<void>("update_mod", { instanceId, update }),
  updateAllMods: (instanceId: string) =>
    call<string[]>("update_all_mods", { instanceId }),
  updateAllModsEverywhere: () =>
    call<GlobalUpdateReport>("update_all_mods_everywhere"),
  listPacks: (instanceId: string, kind: string) =>
    call<PackEntry[]>("list_packs", { instanceId, kind }),
  togglePack: (instanceId: string, kind: string, fileName: string, enabled: boolean) =>
    call<string>("toggle_pack", { instanceId, kind, fileName, enabled }),
  deletePack: (instanceId: string, kind: string, fileName: string) =>
    call<void>("delete_pack", { instanceId, kind, fileName }),
  addPacks: (instanceId: string, kind: string, files: string[]) =>
    call<string[]>("add_packs", { instanceId, kind, files }),

  listWorlds: (instanceId: string) => call<WorldEntry[]>("list_worlds", { instanceId }),
  getWorldDetails: (instanceId: string, folder: string) =>
    call<WorldDetails>("get_world_details", { instanceId, folder }),
  updateWorld: (instanceId: string, folder: string, edit: WorldEdit) =>
    call<WorldEntry>("update_world", { instanceId, folder, edit }),
  duplicateWorld: (instanceId: string, folder: string) =>
    call<WorldEntry>("duplicate_world", { instanceId, folder }),
  renameWorldFolder: (instanceId: string, folder: string, newFolder: string) =>
    call<WorldEntry>("rename_world_folder", { instanceId, folder, newFolder }),
  exportWorld: (instanceId: string, folder: string, destination: string) =>
    call<string>("export_world", { instanceId, folder, destination }),
  importWorld: (instanceId: string, sourcePath: string) =>
    call<WorldEntry>("import_world", { instanceId, sourcePath }),
  setWorldIcon: (instanceId: string, folder: string, sourcePath: string) =>
    call<WorldEntry>("set_world_icon", { instanceId, folder, sourcePath }),
  getGameOptions: (instanceId: string) =>
    call<GameOptions>("get_game_options", { instanceId }),
  saveGameOptions: (instanceId: string, options: GameOptions) =>
    call<GameOptions>("save_game_options", { instanceId, options }),
  applyGameOptionsPreset: (instanceId: string, preset: string) =>
    call<GameOptions>("apply_game_options_preset", { instanceId, preset }),
  resetGameOptions: (instanceId: string) =>
    call<GameOptions>("reset_game_options", { instanceId }),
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
  screenshotThumbnail: (instanceId: string, path: string) =>
    call<string>("screenshot_thumbnail", { instanceId, path }),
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
  launchInstance: (instanceId: string, quickJoin?: string, safeMode?: boolean) =>
    call<number>("launch_instance", { instanceId, quickJoin, safeMode }),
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

export interface Settings {
  language: string;
  theme: "light" | "dark" | "system" | string;
  accent: "green" | "blue" | "sky" | "yellow" | "orange" | "red" | "gray" | "custom" | string;

  customAccent: string;
  uiScale: "small" | "normal" | "large" | string;
  startPage: "home" | "instances" | "browse" | string;
  reduceMotion: boolean;
  dataDir: string | null;
  memoryMinMb: number;
  memoryMaxMb: number;
  jvmArgs: string;
  gameArgs: string;
  downloadThreads: number;
  speedLimitKbps: number;
  proxy: string;
  discordRpc: boolean;
  musicIntegration: boolean;
  musicWidgetPosition: "sidebar" | "corner" | "off" | string;
  closeOnLaunch: boolean;
  minimizeOnLaunch: boolean;

  openOnGameExit: boolean;
  curseforgeApiKey: string;
  microsoftClientId: string;
  modrinthUserAgent: string;
  autoInstallDependencies: boolean;
  autoUpdateLauncher: boolean;
  updateChannel: "stable" | "beta" | string;
  lastInstance: string | null;
  showSnapshots: boolean;
  showOldVersions: boolean;
  onboarded: boolean;
  activeAccount: string | null;
  lunexSkins: boolean;
  skinServiceUrl: string;
}

export interface AccountRecord {
  id: string;
  username: string;
  uuid: string;
  kind: "microsoft" | "offline" | string;
  skinModel: string;
  createdAt: number;
  lastUsed: number;
  lunexAccountId: string | null;
}

export interface InstanceUsage {
  instanceId: string;
  bytes: number;
}

export interface GlobalUpdateReport {
  updated: number;
  instances: number;
  errors: string[];
}

export interface RuntimeJava {
  major: number;
  path: string;
  bytes: number;
  version: string | null;
  vendor: string | null;
  valid: boolean;
}

export interface BackupResult {
  path: string;
  bytes: number;
}

export interface LoaderInfo {
  type: string;
  version: string;
}

export interface InstanceSettings {
  memoryMinMb: number;
  memoryMaxMb: number;
  jvmArgs: string;
  gameArgs: string;
  javaPath: string;
  width: number;
  height: number;
  fullscreen: boolean;
  preLaunch: string;
  postLaunch: string;
  performancePreset: "balanced" | "aggressive" | "none" | string;
  autoBackupSaves: boolean;
  backupKeep: number;
}

export interface Instance {
  id: string;
  name: string;
  icon: string | null;
  gameVersion: string;
  loader: LoaderInfo;
  versionId: string;
  group: string | null;
  createdAt: number;
  lastPlayed: number | null;
  playTimeSecs: number;
  settings: InstanceSettings;
}

export interface SystemInfo {
  os: string;
  arch: string;
  totalMemoryMb: number;
  version: string;
  dataDir: string;
}

export interface Bootstrap {
  settings: Settings;
  accounts: AccountRecord[];
  instances: Instance[];
  groups: string[];
  activeAccount: string | null;
  system: SystemInfo;
}

export interface VersionSummary {
  id: string;
  type: string;
  url: string;
  time: string;
  releaseTime: string;
  sha1?: string | null;
  complianceLevel?: number | null;
}

export interface VersionManifest {
  latest: { release: string; snapshot: string };
  versions: VersionSummary[];
}

export interface VersionDetails {
  id: string;
  kind: string | null;
  mainClass: string | null;
  inheritsFrom: string | null;
  assets: string | null;
  releaseTime: string | null;
  javaMajor: number | null;
  libraryCount: number;
  hasClient: boolean;
  modernArguments: boolean;
}

export interface LoaderVersion {
  version: string;
  stable: boolean;
  gameVersion: string;
}

export interface InstallResult {
  versionId: string;
  baseId: string;
  javaMajor: number;
  libraries: number;
  assets: string;
}

export interface GameStatus {
  running: boolean;
  instanceId: string | null;
  pid: number;
}

export interface ModEntry {
  fileName: string;
  title: string;
  version: string;
  modId: string | null;
  enabled: boolean;
  size: number;
  sha1: string | null;
  icon: string | null;
  source: string | null;
  projectId: string | null;
  installedVersionId: string | null;

  loaders?: string[];

  minecraftRequirement?: string | null;

  dependencies?: string[];
}

export interface ModMigrationReplacement {
  sourceFile: string;
  fileName: string;
  title: string;
  fromVersion: string | null;
  toVersion: string | null;
  source: string | null;
  overwroteExisting: boolean;
}

export interface ModMigrationIssue {
  sourceFile: string;
  title: string;
  reason: string;
  detail: string | null;
  projectUrl: string | null;
}

export interface ModMigrationDependency {
  sourceFile: string;
  projectId: string;
  versionId: string | null;
  title: string;
  version: string | null;
  fileName: string;
  source: string | null;
}

export interface ModBackup {
  fileName: string;
  size: number;
  createdAt: number;
  automatic: boolean;
  reason: string;
  modCount: number;
}

export interface ModMigrationResult {
  copied: string[];
  replaced: ModMigrationReplacement[];
  overwritten: string[];
  unchanged: string[];
  moved: string[];
  dependencies: ModMigrationDependency[];
  unresolvedDependencies: ModMigrationIssue[];
  conflicts: string[];
  missing: string[];
  failed: string[];
  unavailable: ModMigrationIssue[];
  warnings: string[];
}

export interface PackEntry {
  fileName: string;
  title: string;
  size: number;
  isDir: boolean;
  enabled: boolean;
  sha1: string | null;
  source: string | null;
  projectId: string | null;
}

export interface WorldEntry {
  folder: string;
  name: string;
  size: number;
  lastPlayed: number | null;
  lastModified: number;
  gameMode: string | null;
  difficulty: string | null;
  hardcore: boolean;
  cheats: boolean;
  version: string | null;
  seed: string | null;
  icon: string | null;
}

export interface WorldEdit {
  name: string;
  gameMode: string;
  difficulty: string;
  cheats: boolean;
  hardcore?: boolean | null;
}

export interface WorldStatEntry {
  id: string;
  name: string;
  count: number;
}

export interface WorldStats {
  blocksMined: number;
  mobsKilled: number;
  deaths: number;
  distanceMeters: number;
  playTimeSeconds: number;
  topMined: WorldStatEntry[];
  topKilled: WorldStatEntry[];
  hasStats: boolean;
}

export interface WorldAdvancement {
  id: string;
  title: string;
  category: string;
  done: boolean;
}

export interface WorldDetails {
  world: WorldEntry;
  stats: WorldStats;
  advancements: WorldAdvancement[];
  advancementTotal: number;
  advancementCompleted: number;
}

export interface GameOptions {
  renderDistance: number;
  simulationDistance: number;
  graphicsMode: "fast" | "fancy" | "fabulous" | string;
  particles: number;
  clouds: boolean;
  enableVsync: boolean;
  maxFps: number;
  guiScale: number;
  brightness: number;
  fov: number;
  mipmapLevels: number;
  hasFile: boolean;
}

export interface WorldBackup {
  fileName: string;
  path: string;
  size: number;
  modified: number;
  automatic: boolean;
}

export interface ModIssue {
  title: string;
  fileName: string;
  reason: string;
  detail: string;
}

export interface ModAnalysis {
  enabled: number;
  conflicts: ModIssue[];
  duplicates: string[];
  missing: ModIssue[];
}

export interface ServerEntry {
  name: string;
  ip: string;
  icon: string | null;
  acceptTextures: boolean;
  hidden: boolean;
}

export interface ServerStatus {
  address: string;
  online: boolean;
  motd: string | null;
  playersOnline: number;
  playersMax: number;
  latencyMs: number | null;
  version: string | null;
  favicon: string | null;
  error: string | null;
}

export interface AppRelease {
  version: string;
  tag: string;
  name: string;
  publishedAt: string | null;
  prerelease: boolean;
}

export interface FileEntry {
  name: string;
  path: string;
  size: number;
  modified: number;
  isDir: boolean;
}

export interface CrashHint {
  code: string;
  title: string;
  message: string;
}

export interface CrashReport {
  path: string | null;
  content: string | null;
  hints: CrashHint[];
}

export interface ModUpdate {
  fileName: string;
  title: string;
  currentVersion: string;
  newVersion: string;
  source: string;
  projectId: string;
  versionId: string;
  downloadUrl: string | null;
  newFileName: string;
  sha1: string | null;
  manual: boolean;
  projectUrl: string | null;
  versionType?: string | null;
}

export interface ModUpdatePref {
  key?: string;
  projectId: string;
  fileName: string;
  title?: string;
  pinnedVersion?: string | null;
  ignoredVersionId?: string | null;
  ignoredVersion?: string | null;
  channel?: "release" | "beta" | "alpha" | string | null;
}

export interface ModUpdateHistoryEntry {
  id: string;
  checkedAt: number;
  updatesFound: number;
  updated: number;
  kind: string;
}

export interface ModUpdateState {
  prefs: ModUpdatePref[];
  history: ModUpdateHistoryEntry[];
}

export interface ModVersionEntry {
  backupFileName: string;
  modFileName: string;
  versionId: string;
  versionTitle: string;
  source: string;
  projectId: string;
  sha1: string | null;
  installedAt: number;
  backupCreatedAt: number;
  automatic: boolean;
  reason: string;
}

export interface UpdateCheckResult {
  updates: ModUpdate[];
  warnings: string[];
}

export interface ProjectSummary {
  id: string;
  source: string;
  slug: string;
  name: string;
  summary: string;
  iconUrl: string | null;
  author: string;
  downloads: number;
  followers: number;
  categories: string[];
  projectType: string;
  updated: string | null;
  gameVersions: string[];
  loaders: string[];
}

export interface GalleryImage {
  url: string;
  title: string | null;
  description: string | null;
  featured: boolean;
}

export interface ProjectLink {
  label: string;
  url: string;
}

export interface ProjectDetail extends ProjectSummary {
  body: string;
  gallery: GalleryImage[];
  links: ProjectLink[];
  license: string | null;
}

export interface ContentFile {
  url: string | null;
  filename: string;
  size: number;
  primary: boolean;
  sha1: string | null;
  sha512: string | null;
}

export interface Dependency {
  projectId: string | null;
  versionId: string | null;
  kind: string;
  name: string | null;
}

export interface ProjectVersion {
  id: string;
  projectId: string;
  name: string;
  versionNumber: string;
  changelog: string | null;
  gameVersions: string[];
  loaders: string[];
  datePublished: string | null;
  downloads: number;
  files: ContentFile[];
  dependencies: Dependency[];
}

export interface SearchQuery {
  query: string;
  source: string;
  projectType: string;
  gameVersion: string | null;
  loader: string | null;
  category: string | null;
  sort: string;
  offset: number;
  limit: number;
}

export interface SearchResult {
  hits: ProjectSummary[];
  total: number;
  offset: number;
  source: string;
  warning: string | null;
}

export interface InstalledItem {
  title: string;
  fileName: string;
  version: string;
  source: string;
  projectId: string;
}

export interface ManualFile {
  projectId: string;
  title: string;
  fileName: string;
  url: string;
  reason: string;
}

export interface InstallOutcome {
  installed: InstalledItem[];
  manual: ManualFile[];
  skipped: string[];
}

export interface ModpackInfo {
  name: string;
  version: string;
  gameVersion: string;
  loader: LoaderInfo;
  fileCount: number;
}

export interface ModpackInstallResult {
  instance: Instance;
  manual: ManualFile[];
}

export interface Cape {
  id: string;
  state: string;
  url: string;
  alias: string | null;
}

export interface SkinData {
  skinUrl: string | null;
  skinModel: string;
  capes: Cape[];
  activeCape: string | null;
  applied: SkinApplyResult[];
  lunexPublished: boolean;
  lunexMessage: string | null;
}

export interface SkinApplyResult {
  instanceId: string;
  instanceName: string;
  ok: boolean;
  cslInstalled: boolean;
  message: string | null;
}

export interface SkinLookup {
  name: string;
  found: boolean;
  skinDataUrl: string | null;
  model: string | null;
  message: string | null;
}

export interface DeviceCodeInfo {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
  message: string;
}

export interface LoginEvent {
  ok: boolean;
  account: AccountRecord | null;
  skinUrl: string | null;
  capes: Cape[];
  code: string | null;
  message: string | null;
}

export interface JavaInfo {
  path: string;
  version: string;
  major: number;
  vendor: string;
  arch: string;
}

export interface ImportCandidate {
  id: string;
  name: string;
  source: string;
  path: string;
  gameVersion: string | null;
  loader: string | null;
  loaderVersion: string | null;
  icon: string | null;
}

export interface DownloadProgress {
  jobId: string;
  label: string;
  completedFiles: number;
  totalFiles: number;
  bytesDone: number;
  bytesTotal: number;
  speedBps: number;
  current: string[];
}

export interface DownloadFinished {
  jobId: string;
  label: string;
  success: boolean;
  cancelled: boolean;
  message: string | null;
}

export interface TaskProgress {
  id: string;
  title: string;
  message: string;
  progress: number;
}

export interface DownloadStatus {
  busy: boolean;
  labels: string[];
}

export interface UpdateInfo {
  available: boolean;
  version: string | null;
  currentVersion: string | null;
  notes: string | null;
  date: string | null;
  error: string | null;
}

export interface IntegrityReport {
  checked: number;
  broken: string[];
}

export interface GameStarted {
  instanceId: string;
  pid: number;
  startedAt: number;
}

export interface GameLog {
  instanceId: string;
  line: string;
  level: "info" | "warn" | "error" | "debug" | string;
}

export interface GameStopped {
  instanceId: string;
  exitCode: number | null;
  killed: boolean;
  playTimeSeconds: number;
}

export interface GameCrash {
  instanceId: string;
  exitCode: number | null;
  hints: CrashHint[];
  crashReport: string | null;
  logPath: string | null;
}

export interface MediaSessionInfo {
  id: string;
  app: string;
  playing: boolean;
  active: boolean;
}

export interface MediaSnapshot {

  active: boolean;
  title: string;
  artist: string;
  album: string;

  app: string;
  sessionId: string;
  sessions: MediaSessionInfo[];
  playing: boolean;
  positionMs: number;
  durationMs: number;

  volume: number;
  muted: boolean;
  appVolume: boolean;
  hasThumbnail: boolean;
  canNext: boolean;
  canPrev: boolean;
  canToggle: boolean;
  canSeek: boolean;

  artVersion: number;

  art: string | null;
}

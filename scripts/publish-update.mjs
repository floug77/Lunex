import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repo = "floug77/Lunex";
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const version = pkg.version;

function arg(name, fallback = null) {
  const index = process.argv.indexOf(`--${name}`);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

const channel = arg("channel", "stable");
if (!["stable", "beta"].includes(channel)) {
  throw new Error(`Unknown channel: ${channel}`);
}

const notes = arg("notes", `Lunex ${version}`);
const tag = channel === "beta" ? "beta" : `v${version}`;
const title = channel === "beta" ? "Lunex Beta" : `Lunex ${version}`;

const nsisDir = join(root, "src-tauri", "target", "release", "bundle", "nsis");
const msiDir = join(root, "src-tauri", "target", "release", "bundle", "msi");
const setupName = `Lunex_${version}_x64-setup.exe`;
const msiName = `Lunex_${version}_x64_en-US.msi`;
const setupPath = join(nsisDir, setupName);
const setupSigPath = `${setupPath}.sig`;
const msiPath = join(msiDir, msiName);
const msiSigPath = `${msiPath}.sig`;
const portablePath = join(root, "src-tauri", "target", "release", "lunex.exe");

for (const path of [setupPath, setupSigPath]) {
  if (!existsSync(path)) {
    throw new Error(`Missing build artifact: ${path}`);
  }
}

const signature = readFileSync(setupSigPath, "utf8").trim();
const assetUrl = `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(setupName)}`;
const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: assetUrl,
    },
  },
};

const releaseDir = join(root, "release", `Lunex-${version}-win64`);
mkdirSync(releaseDir, { recursive: true });
const manifestPath = join(releaseDir, "latest.json");
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");

function gh(args) {
  return execFileSync("gh", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
}

function releaseExists() {
  try {
    gh(["release", "view", tag, "--repo", repo]);
    return true;
  } catch {
    return false;
  }
}

if (!releaseExists()) {
  const createArgs = [
    "release",
    "create",
    tag,
    "--repo",
    repo,
    "--title",
    title,
    "--notes",
    notes,
  ];
  if (channel === "beta") createArgs.push("--prerelease");
  else createArgs.push("--latest");
  gh(createArgs);
} else {
  const editArgs = [
    "release",
    "edit",
    tag,
    "--repo",
    repo,
    "--title",
    title,
    "--notes",
    notes,
  ];
  if (channel === "beta") editArgs.push("--prerelease");
  else editArgs.push("--latest");
  gh(editArgs);
}

const assets = [setupPath, setupSigPath, manifestPath];
if (existsSync(msiPath)) assets.push(msiPath);
if (existsSync(msiSigPath)) assets.push(msiSigPath);
if (existsSync(portablePath)) assets.push(portablePath);

gh(["release", "upload", tag, ...assets, "--repo", repo, "--clobber"]);

console.log(`Published ${channel} ${version}`);
console.log(`Release: https://github.com/${repo}/releases/tag/${tag}`);
console.log(`Manifest: ${manifestPath}`);
console.log(`Asset: ${assetUrl}`);

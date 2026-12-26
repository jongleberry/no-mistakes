// The tagged manifest and plan are the recovery point, even after main moves.
import { execFileSync } from "node:child_process";
import { appendFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";

const name = "eslint-plugin-no-mistakes";
const directory = `packages/${name}`;
const manifest = `${directory}/package.json`;
const plan = ".github/eslint-release.json";
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
const read = (tag, file) => JSON.parse(git("show", `refs/tags/${tag}:${file}`));
const write = (file, data) => writeFileSync(file, JSON.stringify(data, null, 2) + "\n");

function tagFor(version) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
    throw new Error("Expected a release version like 0.118.0");
  }
  const tag = `${name}-v${version}`;
  if (git("tag", "--list", tag)) return tag;
  // A later Rust-only tag can have the same number as a plugin version.
  const shared = `v${version}`;
  if (git("ls-tree", "--name-only", `refs/tags/${shared}`, ".github/scripts/eslint-release.mts")) {
    throw new Error(`${shared} is a Rust-only release`);
  }
  return shared;
}

function contents(dir) {
  const [{ files }] = JSON.parse(execFileSync("npm", [
    "pack", "--dry-run", "--ignore-scripts", "--json", "--workspaces=false",
  ], { cwd: dir, encoding: "utf8" }));
  const { version, devDependencies, scripts, "//": comment, ...runtime } =
    JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const published = new Map();
  for (const { path, mode } of files) {
    if (path !== "package.json") published.set(path, [mode & 0o111, readFileSync(join(dir, path))]);
  }
  return { runtime, published };
}

function requireChange(tag) {
  const temp = mkdtempSync(join(tmpdir(), "eslint-release-"));
  try {
    const archive = join(temp, "previous.tar");
    git("archive", "-o", archive, `refs/tags/${tag}:${directory}`);
    execFileSync("tar", ["-xf", archive, "-C", temp]);
    if (isDeepStrictEqual(contents(temp), contents(directory))) {
      throw new Error(`No published files or runtime or peer dependencies changed since ${tag}`);
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

export function prepare(bump, resume) {
  const pkg = JSON.parse(readFileSync(manifest, "utf8"));
  const current = resume || pkg.version;
  const tag = tagFor(current);
  const tagged = read(tag, manifest);
  if (tagged.name !== name || tagged.version !== current) throw new Error(`Invalid manifest at ${tag}`);
  if (resume) {
    const sha = git("rev-parse", `refs/tags/${tag}^{commit}`);
    const previous = tag.startsWith("v") ? "" : read(tag, plan).previous;
    return { version: current, tag, previous, sha };
  }
  requireChange(tag);
  const parts = current.split(".").map(Number);
  const index = ["major", "minor", "patch"].indexOf(bump);
  if (index < 0) throw new Error("Expected major, minor or patch");
  parts[index]++;
  parts.fill(0, index + 1);
  const version = parts.join(".");
  const release = { version, tag: `${name}-v${version}`, previous: tag };
  write(manifest, { ...pkg, version });
  write(plan, release);
  return release;
}

if (import.meta.main) {
  const result = prepare(process.env.BUMP, process.env.RESUME_VERSION);
  for (const [key, value] of Object.entries(result)) {
    appendFileSync(process.env.GITHUB_OUTPUT, `${key}=${value}\n`);
  }
}

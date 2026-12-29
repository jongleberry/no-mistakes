// Package publishable workspace crates via `cargo publish --dry-run --no-verify`
// and verify all unpacked tarballs in one `cargo check` pass so shared crates
// (especially `no-mistakes-core`) compile once instead of once per dependent crate.
// Trade-off: workspace-wide `cargo check` unifies features across archives and skips
// codegen/linking; isolated per-crate feature sets and full builds remain verified by
// `validate-packages` in `release.yml` (plus `quality-rust` and `linux-runtime`).

import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";

type MetadataPackage = { id: string; name: string; version: string; publish: string[] | null };
type CargoMetadata = { workspace_members: string[]; packages: MetadataPackage[] };
type PackagedCrate = { name: string; version: string; archiveName: string; dirName: string };
type CommandResult = { status: number | null; stdout?: string; stderr?: string; error?: Error };
type EnvMap = Record<string, string | undefined>;
type Runner = (
  command: string,
  args: string[],
  options: {
    cwd: string;
    env: EnvMap;
    encoding?: BufferEncoding;
    stdio: "inherit" | ["ignore", "pipe", "pipe"];
    maxBuffer?: number;
  },
) => CommandResult;

function publishablePackages(metadata: CargoMetadata): PackagedCrate[] {
  const members = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((pkg) => members.has(pkg.id) && (pkg.publish === null || pkg.publish.length > 0))
    .map((pkg) => ({
      name: pkg.name,
      version: pkg.version,
      archiveName: `${pkg.name}-${pkg.version}.crate`,
      dirName: `${pkg.name}-${pkg.version}`,
    }))
    .sort((left, right) => left.name.localeCompare(right.name));
}

function findPackagedArchives(packageDir: string, packages: PackagedCrate[]) {
  const tmpCrateDir = path.join(packageDir, "tmp-crate");
  const missing: string[] = [];
  const archives = packages.map((pkg) => {
    const archivePath = [
      path.join(tmpCrateDir, pkg.archiveName),
      path.join(packageDir, pkg.archiveName),
    ].find((candidate) => existsSync(candidate));
    if (!archivePath) missing.push(pkg.archiveName);
    return { pkg, archivePath: archivePath ?? "" };
  });
  if (missing.length > 0) {
    throw new Error(`Missing packaged crate archive(s) in ${packageDir}: ${missing.join(", ")}`);
  }
  return archives;
}

// `cargo publish` flattens `[workspace.package]`, `[workspace.lints]`, and
// `[workspace.dependencies]` into each archive's `Cargo.toml` and rewrites path
// dependencies to registry versions; `[patch.crates-io]` redirects them locally.
function buildSyntheticWorkspaceManifest(packages: PackagedCrate[]): string {
  const members = packages.map((pkg) => `  ${JSON.stringify(pkg.dirName)},`);
  const patches = packages.map((pkg) => `${pkg.name} = { path = ${JSON.stringify(pkg.dirName)} }`);
  return `[workspace]\nmembers = [\n${members.join("\n")}\n]\nresolver = "2"\n\n[patch.crates-io]\n${patches.join("\n")}\n`;
}

// Drop cached workspace crate artifacts (including build scripts that bake
// `env!("CARGO_MANIFEST_DIR")` at compile time) while keeping cached third-party
// dependencies from `Swatinem/rust-cache` intact.
function pruneWorkspaceBuildArtifacts(targetDir: string, packages: PackagedCrate[]) {
  const exact = new Set<string>();
  const prefixes: string[] = [];
  for (const { name } of packages) {
    const ident = name.replaceAll("-", "_");
    exact.add(name);
    exact.add(ident);
    prefixes.push(`${name}-`, `${ident}-`, `lib${ident}-`);
  }
  for (const subdir of ["build", ".fingerprint", "deps", "incremental"]) {
    const dir = path.join(targetDir, "debug", subdir);
    if (!existsSync(dir)) continue;
    for (const entry of readdirSync(dir)) {
      if (exact.has(entry) || prefixes.some((prefix) => entry.startsWith(prefix))) {
        rmSync(path.join(dir, entry), { recursive: true, force: true });
      }
    }
  }
}

function runCommand(
  runner: Runner,
  command: string,
  args: string[],
  cwd: string,
  env: EnvMap,
  capture = false,
): CommandResult {
  const result = runner(command, args, {
    cwd,
    env,
    encoding: capture ? "utf8" : undefined,
    stdio: capture ? ["ignore", "pipe", "pipe"] : "inherit",
    maxBuffer: capture ? 64 * 1024 * 1024 : undefined,
  });
  if (result.error) throw result.error;
  return result;
}

function copyVerificationInputs(repoRoot: string, verifyDir: string) {
  cpSync(path.join(repoRoot, "Cargo.lock"), path.join(verifyDir, "Cargo.lock"));
  const cargoConfig = path.join(repoRoot, ".cargo", "config.toml");
  if (existsSync(cargoConfig)) {
    mkdirSync(path.join(verifyDir, ".cargo"), { recursive: true });
    cpSync(cargoConfig, path.join(verifyDir, ".cargo", "config.toml"));
  }
}

function unpackArchives(
  archives: { pkg: PackagedCrate; archivePath: string }[],
  verifyDir: string,
  env: EnvMap,
  runner: Runner,
) {
  for (const { pkg, archivePath } of archives) {
    const unpack = runCommand(
      runner,
      "tar",
      ["-xzf", archivePath, "-C", verifyDir],
      verifyDir,
      env,
    );
    if (unpack.status !== 0) {
      throw new Error(`Failed to unpack ${archivePath} (exit ${unpack.status ?? 1})`);
    }
    if (!existsSync(path.join(verifyDir, pkg.dirName, "Cargo.toml"))) {
      throw new Error(`Unpacked archive ${archivePath} is missing ${pkg.dirName}/Cargo.toml`);
    }
  }
}

function verifyPackagedCrates(options?: {
  repoRoot?: string;
  env?: EnvMap;
  runner?: Runner;
  stderr?: { write(chunk: string): unknown };
}): number {
  const repoRoot = options?.repoRoot ?? process.cwd();
  const env = { ...process.env, ...options?.env };
  const runner: Runner = options?.runner ?? (spawnSync as unknown as Runner);
  const stderr = options?.stderr ?? process.stderr;
  const cargoEnv = { ...env, CARGO_PROFILE_DEV_DEBUG: env.CARGO_PROFILE_DEV_DEBUG ?? "0" };
  const targetDir = cargoEnv.CARGO_TARGET_DIR
    ? path.resolve(repoRoot, cargoEnv.CARGO_TARGET_DIR)
    : path.join(repoRoot, "target");
  const packageDir = path.join(targetDir, "package");

  const meta = runCommand(
    runner,
    "cargo",
    ["metadata", "--no-deps", "--locked", "--format-version", "1"],
    repoRoot,
    cargoEnv,
    true,
  );
  if (meta.status !== 0) {
    if (meta.stderr) stderr.write(meta.stderr);
    return meta.status ?? 1;
  }
  const packages = publishablePackages(JSON.parse(meta.stdout ?? "{}") as CargoMetadata);
  if (packages.length === 0) throw new Error("No publishable workspace crates found.");

  rmSync(packageDir, { recursive: true, force: true });
  const dryRun = runCommand(
    runner,
    "cargo",
    ["publish", "--dry-run", "--locked", "--workspace", "--no-verify"],
    repoRoot,
    cargoEnv,
  );
  if (dryRun.status !== 0) return dryRun.status ?? 1;

  const fetch = runCommand(runner, "cargo", ["fetch", "--locked"], repoRoot, cargoEnv);
  if (fetch.status !== 0) return fetch.status ?? 1;

  const archives = findPackagedArchives(packageDir, packages);
  const verifyDir = mkdtempSync(path.join(cargoEnv.RUNNER_TEMP || os.tmpdir(), "package-verify-"));
  try {
    unpackArchives(archives, verifyDir, cargoEnv, runner);
    writeFileSync(path.join(verifyDir, "Cargo.toml"), buildSyntheticWorkspaceManifest(packages));
    copyVerificationInputs(repoRoot, verifyDir);
    pruneWorkspaceBuildArtifacts(targetDir, packages);
    const check = runCommand(
      runner,
      "cargo",
      ["check", "--offline", "--workspace", "--lib", "--bins"],
      verifyDir,
      { ...cargoEnv, CARGO_INCREMENTAL: "0", CARGO_TARGET_DIR: targetDir },
    );
    return check.status ?? 1;
  } finally {
    rmSync(verifyDir, { recursive: true, force: true });
  }
}

if (import.meta.main) {
  process.exit(verifyPackagedCrates());
}

export {
  buildSyntheticWorkspaceManifest,
  findPackagedArchives,
  pruneWorkspaceBuildArtifacts,
  publishablePackages,
  verifyPackagedCrates,
};

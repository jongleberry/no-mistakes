import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { collectCargoUnits } from "./native-cargo-units.mts";

const HEX16_RE = /^[0-9a-f]{16}$/;
const NEW_BUILD_UNIT_RE = /(?:^|\/)debug\/build\/([^/]+)\/([0-9a-f]{16})(?:\/|$)/;
const LEGACY_BUILD_UNIT_RE = /(?:^|\/)debug\/build\/([^/]+-([0-9a-f]{16}))(?:\/|$)/;
const LEGACY_DEPS_HASH_RE = /(?:^|\/)debug\/deps\/[^/]+-([0-9a-f]{16})(?:[.\-]|$)/;
const UPLIFTED_DEBUG_RE = /(?:^|\/)debug\/([^/]+)$/;
const CARGO_LOG_BUILD_UNIT_RE = /debug[/\\]build[/\\]([^/\\'"\s]+)[/\\]([0-9a-f]{16})[/\\]out/g;
const ENTRY_HASH_RE = /-([0-9a-f]{16})(?:[.\-]|$)/;

function logicalPath(filename, root, targetDirectory) {
  const paths = /^[A-Za-z]:[\\/]/.test(root) ? path.win32 : path;
  const absolute = paths.resolve(root, filename);
  const relativeTarget = paths.relative(paths.resolve(root, targetDirectory), absolute);
  if (
    relativeTarget !== ".." &&
    !relativeTarget.startsWith(`..${paths.sep}`) &&
    !paths.isAbsolute(relativeTarget)
  ) {
    return `target/${relativeTarget.split(paths.sep).join("/")}`;
  }
  return paths.relative(root, absolute).split(paths.sep).join("/");
}

function collectBuildScripts(output, { root, targetDirectory = "target" }) {
  if (typeof root !== "string" || !root) throw new Error("Build script collection requires root");
  const outDirs = new Set();
  for (const line of String(output).split(/\r?\n/)) {
    if (!/"reason"\s*:\s*"build-script-executed"/.test(line)) continue;
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      continue;
    }
    if (message?.reason === "build-script-executed" && typeof message.out_dir === "string") {
      outDirs.add(logicalPath(message.out_dir, root, targetDirectory));
    }
  }
  return { schemaVersion: 1, outDirs: [...outDirs].sort() };
}

function packageNameFromId(packageId) {
  if (typeof packageId !== "string" || !packageId) return null;
  if (packageId.includes("#")) {
    const [prefix, fragment] = packageId.split("#");
    if (fragment.includes("@")) return fragment.split("@")[0];
    return prefix.split("/").at(-1) || null;
  }
  return packageId.split(" ")[0] || null;
}

function addUnit(unitMap, pkg, hash) {
  if (!unitMap.has(pkg)) unitMap.set(pkg, new Set());
  unitMap.get(pkg).add(hash);
}

function sha256File(filePath) {
  return createHash("sha256").update(fs.readFileSync(filePath)).digest("hex");
}

function findUpliftedHashDirs(debugDir, pkg, upliftedFile) {
  const pkgDir = path.join(debugDir, "build", pkg);
  if (!fs.existsSync(pkgDir) || !fs.existsSync(upliftedFile)) return [];
  const targetStat = fs.lstatSync(upliftedFile, { bigint: true });
  if (!targetStat.isFile()) return [];
  const matched = [];
  let targetDigest = null;
  for (const entry of fs.readdirSync(pkgDir, { withFileTypes: true })) {
    if (!entry.isDirectory() || !HEX16_RE.test(entry.name)) continue;
    const outDir = path.join(pkgDir, entry.name, "out");
    if (!fs.existsSync(outDir)) continue;
    for (const file of fs.readdirSync(outDir, { withFileTypes: true })) {
      if (!file.isFile()) continue;
      const candidate = path.join(outDir, file.name);
      const stat = fs.lstatSync(candidate, { bigint: true });
      if (stat.dev === targetStat.dev && stat.ino === targetStat.ino) {
        matched.push(entry.name);
        break;
      }
      if (stat.size === targetStat.size) {
        targetDigest ??= sha256File(upliftedFile);
        if (sha256File(candidate) === targetDigest) {
          matched.push(entry.name);
          break;
        }
      }
    }
  }
  return matched;
}

function recordUnitFilename(raw, pkg, debugDir, state) {
  const normalized = String(raw).replace(/\\/g, "/");
  const newMatch = normalized.match(NEW_BUILD_UNIT_RE);
  if (newMatch) {
    addUnit(state.newLayoutUnits, newMatch[1], newMatch[2]);
    return;
  }
  const depsMatch = normalized.match(LEGACY_DEPS_HASH_RE);
  if (depsMatch) {
    state.usesLegacyDeps = true;
    state.legacyHashes.add(depsMatch[1]);
    return;
  }
  const legacyBuild = normalized.match(LEGACY_BUILD_UNIT_RE);
  if (legacyBuild) {
    state.legacyBuildDirs.add(legacyBuild[1]);
    state.legacyHashes.add(legacyBuild[2]);
    return;
  }
  const uplifted = normalized.match(UPLIFTED_DEBUG_RE);
  if (!uplifted || !pkg) return;
  const hashes = findUpliftedHashDirs(debugDir, pkg, path.join(debugDir, uplifted[1]));
  if (hashes.length > 0) {
    for (const hash of hashes) addUnit(state.newLayoutUnits, pkg, hash);
  } else if (fs.existsSync(path.join(debugDir, "build", pkg))) {
    state.keepWholePackages.add(pkg);
  }
}

function recordBuildScriptOutDir(raw, state) {
  const normalized = String(raw).replace(/\\/g, "/");
  const newMatch = normalized.match(NEW_BUILD_UNIT_RE);
  if (newMatch) {
    addUnit(state.newLayoutUnits, newMatch[1], newMatch[2]);
    return;
  }
  const legacyBuild = normalized.match(LEGACY_BUILD_UNIT_RE);
  if (legacyBuild) {
    state.legacyBuildDirs.add(legacyBuild[1]);
    state.legacyHashes.add(legacyBuild[2]);
  }
}

function collectActiveArtifacts({ debugDir, cargoUnits, buildScripts = null, cargoLog = "" }) {
  if (!Array.isArray(cargoUnits?.units) || cargoUnits.units.length === 0) {
    throw new Error("Refusing to prune native cache without recorded Cargo compiler-artifact units");
  }
  const state = {
    newLayoutUnits: new Map(),
    keepWholePackages: new Set(),
    legacyHashes: new Set(),
    legacyBuildDirs: new Set(),
    usesLegacyDeps: false,
  };
  for (const unit of cargoUnits.units) {
    const pkg = packageNameFromId(unit.package_id);
    for (const raw of unit.filenames || []) recordUnitFilename(raw, pkg, debugDir, state);
  }
  for (const raw of buildScripts?.outDirs || []) recordBuildScriptOutDir(raw, state);
  for (const match of String(cargoLog || "").matchAll(CARGO_LOG_BUILD_UNIT_RE)) {
    addUnit(state.newLayoutUnits, match[1], match[2]);
  }
  return state;
}

function measurePath(entryPath, largestFiles, relativePrefix) {
  const stat = fs.lstatSync(entryPath);
  if (!stat.isDirectory()) {
    if (largestFiles) largestFiles.push({ path: relativePrefix, bytes: stat.size });
    return { bytes: stat.size, files: 1 };
  }
  let bytes = 0;
  let files = 0;
  for (const child of fs.readdirSync(entryPath, { withFileTypes: true })) {
    const childPath = path.join(entryPath, child.name);
    const childRel = relativePrefix ? `${relativePrefix}/${child.name}` : child.name;
    const sub = measurePath(childPath, largestFiles, childRel);
    bytes += sub.bytes;
    files += sub.files;
  }
  return { bytes, files };
}

function topEntries(list, limit) {
  return [...list]
    .sort((a, b) => b.bytes - a.bytes || (a.path < b.path ? -1 : a.path > b.path ? 1 : 0))
    .slice(0, limit);
}

function inspectDebugUsage(debugDir, { topLimit = 20 } = {}) {
  if (!fs.existsSync(debugDir)) {
    return { totalBytes: 0, fileCount: 0, topLevel: [], buildPackages: [], depsTopFiles: [], largestFiles: [] };
  }
  const allFiles = [];
  const topLevel = [];
  let totalBytes = 0;
  let fileCount = 0;
  for (const entry of fs.readdirSync(debugDir, { withFileTypes: true })) {
    const entryPath = path.join(debugDir, entry.name);
    const measured = measurePath(entryPath, allFiles, entry.name);
    totalBytes += measured.bytes;
    fileCount += measured.files;
    topLevel.push({ path: entry.isDirectory() ? `${entry.name}/` : entry.name, ...measured });
  }

  const buildPackages = [];
  const buildDir = path.join(debugDir, "build");
  if (fs.existsSync(buildDir)) {
    for (const entry of fs.readdirSync(buildDir, { withFileTypes: true })) {
      if (!entry.isDirectory()) continue;
      const pkgPath = path.join(buildDir, entry.name);
      const hashDirs = fs
        .readdirSync(pkgPath, { withFileTypes: true })
        .filter((child) => child.isDirectory() && HEX16_RE.test(child.name)).length;
      const measured = measurePath(pkgPath, null, entry.name);
      buildPackages.push({ path: entry.name, hashDirs, ...measured });
    }
  }

  const depsFiles = allFiles.filter((item) => item.path.startsWith("deps/"));
  return {
    totalBytes,
    fileCount,
    topLevel: topEntries(topLevel, topLimit),
    buildPackages: topEntries(buildPackages, topLimit),
    depsTopFiles: topEntries(depsFiles, topLimit),
    largestFiles: topEntries(allFiles, topLimit),
  };
}

function formatMiB(bytes) {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

function formatUsageReport(label, usage) {
  const lines = [
    `[native-cache] target/debug (${label}): ${formatMiB(usage.totalBytes)} (${usage.totalBytes} B, ${usage.fileCount} files)`,
    "  by top-level entry:",
    ...usage.topLevel.map((row) => `    ${formatMiB(row.bytes).padStart(10)}  ${row.path} (${row.files} files)`),
  ];
  if (usage.buildPackages.length > 0) {
    lines.push("  largest target/debug/build packages:");
    for (const row of usage.buildPackages) {
      lines.push(
        `    ${formatMiB(row.bytes).padStart(10)}  build/${row.path} (${row.hashDirs} hash dirs, ${row.files} files)`,
      );
    }
  }
  if (usage.depsTopFiles.length > 0) {
    lines.push("  largest files in target/debug/deps:");
    for (const row of usage.depsTopFiles) {
      lines.push(`    ${formatMiB(row.bytes).padStart(10)}  ${row.path}`);
    }
  }
  if (usage.largestFiles.length > 0) {
    lines.push("  largest files in target/debug:");
    for (const row of usage.largestFiles) {
      lines.push(`    ${formatMiB(row.bytes).padStart(10)}  ${row.path}`);
    }
  }
  return lines.join("\n");
}

function collectStaleBuildPaths(debugDir, active) {
  const stale = [];
  const buildDir = path.join(debugDir, "build");
  if (!fs.existsSync(buildDir)) return stale;
  for (const entry of fs.readdirSync(buildDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const entryPath = path.join(buildDir, entry.name);
    const children = fs.readdirSync(entryPath, { withFileTypes: true });
    const hexDirs = children.filter((child) => child.isDirectory() && HEX16_RE.test(child.name));
    if (hexDirs.length === 0 && /-[0-9a-f]{16}$/.test(entry.name)) {
      if (!active.legacyBuildDirs.has(entry.name)) stale.push(entryPath);
      continue;
    }
    if (active.keepWholePackages.has(entry.name)) continue;
    const activeHashes = active.newLayoutUnits.get(entry.name);
    const staleHashes = hexDirs.filter((child) => !activeHashes?.has(child.name));
    if (staleHashes.length > 0 && staleHashes.length === children.length) {
      stale.push(entryPath);
    } else {
      for (const child of staleHashes) stale.push(path.join(entryPath, child.name));
    }
  }
  return stale;
}

function collectStaleLegacyPaths(debugDir, active) {
  const stale = [];
  const depsDir = path.join(debugDir, "deps");
  if (fs.existsSync(depsDir)) {
    for (const entry of fs.readdirSync(depsDir, { withFileTypes: true })) {
      const hash = entry.name.match(ENTRY_HASH_RE)?.[1];
      if (!active.usesLegacyDeps || (hash && !active.legacyHashes.has(hash))) {
        stale.push(path.join(depsDir, entry.name));
      }
    }
  }
  const fpDir = path.join(debugDir, ".fingerprint");
  if (fs.existsSync(fpDir)) {
    const keepLegacyFp = active.usesLegacyDeps || active.legacyBuildDirs.size > 0;
    for (const entry of fs.readdirSync(fpDir, { withFileTypes: true })) {
      const hash = entry.name.match(ENTRY_HASH_RE)?.[1];
      if (!keepLegacyFp || (hash && !active.legacyHashes.has(hash))) {
        stale.push(path.join(fpDir, entry.name));
      }
    }
  }
  const incrementalDir = path.join(debugDir, "incremental");
  if (fs.existsSync(incrementalDir)) {
    for (const entry of fs.readdirSync(incrementalDir, { withFileTypes: true })) {
      stale.push(path.join(incrementalDir, entry.name));
    }
  }
  return stale;
}

function readDiagnosticJson(filePath, label) {
  if (!fs.existsSync(filePath)) return { ok: false, reason: `missing ${label}` };
  try {
    return { ok: true, value: JSON.parse(fs.readFileSync(filePath, "utf8")) };
  } catch (error) {
    return { ok: false, reason: `unreadable ${label}: ${error.message}` };
  }
}

function skipPrune(before, reason, log) {
  log(`::warning::Skipping native cache prune (${reason}); keeping full target/debug`);
  return { skipped: true, reason, before, after: before, stalePaths: [], staleBytes: 0, activeUnitCount: 0 };
}

function readDiagnostics(diagnosticsDir) {
  const logPath = path.join(diagnosticsDir, "cargo.log");
  return {
    unitsReport: readDiagnosticJson(path.join(diagnosticsDir, "cargo-units.json"), "cargo-units.json"),
    scriptsReport: readDiagnosticJson(
      path.join(diagnosticsDir, "build-scripts.json"),
      "build-scripts.json",
    ),
    cargoLog: fs.existsSync(logPath) ? fs.readFileSync(logPath, "utf8") : "",
  };
}

function readCargoMessages(messagesFile, targetDir) {
  if (!fs.existsSync(messagesFile)) {
    const missing = { ok: false, reason: "missing Cargo messages" };
    return { unitsReport: missing, scriptsReport: missing, cargoLog: "" };
  }
  const output = fs.readFileSync(messagesFile, "utf8");
  const scope = { root: process.cwd(), targetDirectory: targetDir };
  return {
    unitsReport: { ok: true, value: collectCargoUnits(output, scope) },
    scriptsReport: { ok: true, value: collectBuildScripts(output, scope) },
    cargoLog: "",
  };
}

function pruneDebugCache({
  targetDir,
  diagnosticsDir,
  messagesFile,
  dryRun = false,
  log = console.log,
}) {
  const debugDir = path.join(targetDir, "debug");
  const before = inspectDebugUsage(debugDir);
  log(formatUsageReport("before prune", before));

  if (!fs.existsSync(debugDir)) {
    return skipPrune(before, "target/debug does not exist", log);
  }
  const { unitsReport, scriptsReport, cargoLog } = messagesFile
    ? readCargoMessages(messagesFile, targetDir)
    : readDiagnostics(diagnosticsDir);
  if (!unitsReport.ok) return skipPrune(before, unitsReport.reason, log);
  if (!Array.isArray(unitsReport.value?.units) || unitsReport.value.units.length === 0) {
    return skipPrune(before, "cargo-units.json recorded no compiler-artifact units", log);
  }
  if (!scriptsReport.ok) return skipPrune(before, scriptsReport.reason, log);
  if (!Array.isArray(scriptsReport.value?.outDirs)) {
    return skipPrune(before, "build-scripts.json is missing outDirs", log);
  }

  const active = collectActiveArtifacts({
    debugDir,
    cargoUnits: unitsReport.value,
    buildScripts: scriptsReport.value,
    cargoLog,
  });
  const stalePaths = [
    ...collectStaleBuildPaths(debugDir, active),
    ...collectStaleLegacyPaths(debugDir, active),
  ];

  let staleBytes = 0;
  for (const stalePath of stalePaths) {
    staleBytes += measurePath(stalePath, null, "").bytes;
    if (!dryRun) fs.rmSync(stalePath, { recursive: true, force: true });
  }

  const activeUnitCount = [...active.newLayoutUnits.values()].reduce((sum, set) => sum + set.size, 0);
  const after = dryRun ? null : inspectDebugUsage(debugDir);
  const afterBytes = after ? after.totalBytes : Math.max(0, before.totalBytes - staleBytes);
  log(
    `[native-cache] ${dryRun ? "dry-run" : "pruned"}: ${formatMiB(before.totalBytes)} -> ${formatMiB(afterBytes)} ` +
      `(${dryRun ? "would remove" : "removed"} ${formatMiB(staleBytes)} across ${stalePaths.length} stale entries; ` +
      `kept ${activeUnitCount} active build units)`,
  );
  if (after) log(formatUsageReport("after prune", after));
  return { skipped: false, before, after, stalePaths, staleBytes, activeUnitCount };
}

function runCli(argv = process.argv.slice(2), options = {}) {
  const [mode, targetDir, input] = argv;
  if (argv.length !== 3 || !["prune", "dry-run", "prune-messages"].includes(mode)) {
    throw new Error(
      "Usage: native-cache-prune.mts {prune|dry-run} <target-dir> <diagnostics-dir> | prune-messages <target-dir> <cargo-messages-file>",
    );
  }
  return pruneDebugCache({
    targetDir,
    ...(mode === "prune-messages" ? { messagesFile: input } : { diagnosticsDir: input }),
    dryRun: mode === "dry-run",
    log: options.log ?? console.log,
  });
}

if (import.meta.main) {
  try {
    runCli();
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

export {
  collectActiveArtifacts,
  collectBuildScripts,
  formatUsageReport,
  inspectDebugUsage,
  packageNameFromId,
  pruneDebugCache,
  runCli,
};

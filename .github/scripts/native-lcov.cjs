const { spawnSync } = require("node:child_process");
const {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} = require("node:fs");
const { dirname, isAbsolute, join, relative, resolve, sep } = require("node:path");
const { escapeRegex, mergeRawProfiles, resolveLlvmTool } = require("./export-tests-dir-lcov.cjs");
const {
  cleanSlashes,
  hasControlChar,
  normalizeLcovRecords,
  normalizeLcovSourcePath,
  normalizeSourcePrefix,
} = require("./native-lcov-normalize.cjs");

function validateWorkspaceFile(rawPath, canonicalWorkspace, resolvedWorkspace, label) {
  if (typeof rawPath !== "string" || !rawPath || hasControlChar(rawPath)) {
    throw new Error(`invalid ${label} path: ${rawPath}`);
  }
  const candidate = resolve(resolvedWorkspace, rawPath);
  if (!existsSync(candidate)) throw new Error(`${label} is missing: ${candidate}`);
  const resolved = realpathSync(candidate);
  const inside = relative(canonicalWorkspace, resolved);
  if (
    !inside ||
    inside === ".." ||
    inside.startsWith(`..${sep}`) ||
    isAbsolute(inside) ||
    !statSync(resolved).isFile()
  ) {
    throw new Error(`${label} is outside the workspace or is not regular: ${rawPath}`);
  }
  return candidate;
}

function loadArchiveObjects(manifestArg, canonicalWorkspace, resolvedWorkspace) {
  const manifestPath = validateWorkspaceFile(
    manifestArg,
    canonicalWorkspace,
    resolvedWorkspace,
    "native archive manifest",
  );
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  if (!Array.isArray(manifest.files) || manifest.files.length === 0) {
    throw new Error(`native archive manifest has no coverage objects: ${manifestPath}`);
  }
  return [
    ...new Set(
      manifest.files.map((entry) => {
        if (!entry || typeof entry.path !== "string" || isAbsolute(entry.path)) {
          throw new Error(`invalid native archive entry in ${manifestPath}`);
        }
        return validateWorkspaceFile(
          entry.path,
          canonicalWorkspace,
          resolvedWorkspace,
          "coverage object",
        );
      }),
    ),
  ];
}

function runLlvmCovExport(llvmCov, mergedProfile, includeRegex, objects, outputFile, env) {
  const fd = openSync(outputFile, "w");
  let result;
  try {
    result = spawnSync(
      llvmCov,
      [
        "export",
        "--format=lcov",
        `--instr-profile=${mergedProfile}`,
        `--include-filename-regex=${includeRegex}`,
        objects[0],
        ...objects.slice(1).map((file) => `-object=${file}`),
      ],
      { env, stdio: ["ignore", fd, "pipe"], encoding: "utf8" },
    );
  } finally {
    closeSync(fd);
  }
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`llvm-cov export exited ${result.status}: ${(result.stderr || "").trim()}`);
  }
}

function escapeWorkflowCommand(text) {
  return String(text).replaceAll("%", "%25").replaceAll("\r", "%0D").replaceAll("\n", "%0A");
}

function reportCorruptProfiles(corrupt, env) {
  for (const { name, size, error } of corrupt) {
    const safeMsg = escapeWorkflowCommand(
      `corrupt native coverage profile ${name} (${size} bytes): ${error}`,
    );
    console.error(`Warning: ${safeMsg}`);
    if (env.GITHUB_ACTIONS === "true") {
      console.error(`::warning title=Corrupt native coverage profile::${safeMsg}`);
    }
  }
}

function exportNativeLcov(
  mode,
  profrawDir,
  targetInput,
  outputPath,
  sourcePrefix,
  workspaceRoot = process.cwd(),
  env = process.env,
) {
  if (
    (mode !== "rust-archive" && mode !== "object") ||
    !profrawDir ||
    !targetInput ||
    !outputPath ||
    !sourcePrefix
  ) {
    throw new Error(
      "usage: native-lcov.cjs <rust-archive|object> <profraw-dir> <manifest-or-object> <output-lcov> <source-prefix> [workspace-root]",
    );
  }
  const resolvedWorkspace = resolve(workspaceRoot);
  const canonicalWorkspace = realpathSync(resolvedWorkspace);
  const normalizedSource = normalizeSourcePrefix(sourcePrefix);
  const sourceDir = join(resolvedWorkspace, ...normalizedSource.split("/"));
  if (!statSync(sourceDir, { throwIfNoEntry: false })?.isDirectory()) {
    throw new Error(`Rust coverage source directory is missing: ${sourceDir}`);
  }
  const resolvedProfrawDir = resolve(resolvedWorkspace, profrawDir);
  if (!statSync(resolvedProfrawDir, { throwIfNoEntry: false })?.isDirectory()) {
    throw new Error(`raw Rust coverage profile directory is missing: ${resolvedProfrawDir}`);
  }
  const mergedProfile = join(resolvedProfrawDir, "merged.profdata");
  const mergeResult = mergeRawProfiles(resolvedProfrawDir, mergedProfile, env, {
    allowPartialCorrupt: true,
    onCorrupt: (corrupt) => reportCorruptProfiles(corrupt, env),
  });
  const profileStat = statSync(mergedProfile, { throwIfNoEntry: false });
  if (!profileStat?.isFile() || profileStat.size === 0) {
    throw new Error(`merged Rust coverage profile is missing or empty: ${mergedProfile}`);
  }
  const objects =
    mode === "rust-archive"
      ? loadArchiveObjects(targetInput, canonicalWorkspace, resolvedWorkspace)
      : [
          validateWorkspaceFile(
            targetInput,
            canonicalWorkspace,
            resolvedWorkspace,
            "coverage object",
          ),
        ];

  const includeRegex = `(^|/|\\\\)${normalizedSource.split("/").map(escapeRegex).join("(/|\\\\)")}(/|\\\\)`;
  const llvmCov = resolveLlvmTool("llvm-cov", env.LLVM_COV);
  const resolvedOutput = resolve(resolvedWorkspace, outputPath);
  mkdirSync(dirname(resolvedOutput), { recursive: true });
  const tempOutput = `${resolvedOutput}.tmp-${process.pid}`;
  try {
    runLlvmCovExport(llvmCov, mergedProfile, includeRegex, objects, tempOutput, env);
    const workspacePrefixes = [
      ...new Set([resolvedWorkspace, canonicalWorkspace].map(cleanSlashes)),
    ];
    const normalized = normalizeLcovRecords(
      readFileSync(tempOutput, "utf8"),
      workspacePrefixes,
      normalizedSource,
      outputPath,
    );
    writeFileSync(tempOutput, normalized, "utf8");
    renameSync(tempOutput, resolvedOutput);
    return { corrupt: mergeResult.corrupt };
  } catch (error) {
    rmSync(tempOutput, { force: true });
    throw error;
  }
}

if (require.main === module) {
  try {
    exportNativeLcov(...process.argv.slice(2));
  } catch (error) {
    console.error(`Native Rust LCOV export failed: ${error.message}`);
    process.exitCode = 1;
  }
}

module.exports = { exportNativeLcov, normalizeLcovRecords, normalizeLcovSourcePath };

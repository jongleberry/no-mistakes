const { spawnSync } = require("node:child_process");
const {
  closeSync,
  existsSync,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
} = require("node:fs");
const { basename, dirname, isAbsolute, join, relative, resolve, sep } = require("node:path");

function resolveLlvmCov(env) {
  if (env.LLVM_COV) {
    if (!existsSync(env.LLVM_COV)) {
      throw new Error(`LLVM_COV does not exist: ${env.LLVM_COV}`);
    }
    return env.LLVM_COV;
  }
  const sysroot = spawnSync("rustc", ["--print", "sysroot"], { encoding: "utf8" });
  const version = spawnSync("rustc", ["-vV"], { encoding: "utf8" });
  if (sysroot.status !== 0 || version.status !== 0) {
    throw new Error("unable to locate rustup llvm-cov binary via rustc");
  }
  const host = version.stdout.match(/^host: (.+)$/m)?.[1];
  if (!host) throw new Error("unable to determine rustc host target");
  const suffix = process.platform === "win32" ? ".exe" : "";
  const candidate = join(sysroot.stdout.trim(), "lib/rustlib", host, "bin", `llvm-cov${suffix}`);
  if (!existsSync(candidate)) {
    throw new Error(`rustup llvm-cov binary is missing: ${candidate}`);
  }
  return candidate;
}

function escapeRegex(text) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function validateObject(file, canonicalTarget) {
  if (typeof file !== "string" || !isAbsolute(file) || /[\x00-\x1f\x7f]/.test(file)) {
    throw new Error(`coverage object must have an absolute regular path: ${file}`);
  }
  const resolved = realpathSync(file);
  const inside = relative(canonicalTarget, resolved);
  if (
    !inside ||
    inside === ".." ||
    inside.startsWith(`..${sep}`) ||
    isAbsolute(inside) ||
    !lstatSync(file).isFile()
  ) {
    throw new Error(`coverage object is outside the target or is not regular: ${file}`);
  }
  return file;
}

function exportTestsDirLcov(
  targetDir,
  workspaceRoot,
  objectsJsonPath,
  outputPath,
  env = process.env,
) {
  if (!targetDir || !workspaceRoot || !objectsJsonPath || !outputPath) {
    throw new Error(
      "usage: export-tests-dir-lcov.cjs <target-dir> <workspace-root> <objects-json> <output-lcov>",
    );
  }
  const resolvedTarget = resolve(targetDir);
  const resolvedWorkspace = resolve(workspaceRoot);
  const mergedProfile = join(resolvedTarget, `${basename(resolvedWorkspace)}.profdata`);
  const profileStat = statSync(mergedProfile, { throwIfNoEntry: false });
  if (!profileStat?.isFile()) {
    throw new Error(`merged Rust coverage profile is missing: ${mergedProfile}`);
  }
  if (profileStat.size === 0) {
    throw new Error(`merged Rust coverage profile is empty: ${mergedProfile}`);
  }

  const sourceDir = join(resolvedWorkspace, "crates/no-mistakes/src/tests");
  if (!statSync(sourceDir, { throwIfNoEntry: false })?.isDirectory()) {
    throw new Error(`production tests command directory is missing: ${sourceDir}`);
  }

  const manifest = JSON.parse(readFileSync(objectsJsonPath, "utf8"));
  if (!Array.isArray(manifest.objects) || manifest.objects.length === 0) {
    throw new Error(`objects inventory has no test binaries: ${objectsJsonPath}`);
  }
  const extra = manifest.nonTestObjects === undefined ? [] : manifest.nonTestObjects;
  if (!Array.isArray(extra)) {
    throw new Error(`objects inventory nonTestObjects must be an array: ${objectsJsonPath}`);
  }
  const canonicalTarget = realpathSync(resolvedTarget);
  const objects = [
    ...new Set(
      [...manifest.objects, ...extra].map((file) => validateObject(file, canonicalTarget)),
    ),
  ];

  const includePrefixes = [...new Set([sourceDir, realpathSync(sourceDir)])].map((dir) =>
    escapeRegex(`${dir}${sep}`),
  );
  const includeFilenameRegex = `^(${includePrefixes.join("|")})`;

  const llvmCov = resolveLlvmCov(env);
  const resolvedOutput = resolve(outputPath);
  mkdirSync(dirname(resolvedOutput), { recursive: true });
  const tempOutput = `${resolvedOutput}.tmp-${process.pid}`;
  const fd = openSync(tempOutput, "w");
  let result;
  try {
    result = spawnSync(
      llvmCov,
      [
        "export",
        "--format=lcov",
        `--instr-profile=${mergedProfile}`,
        `--include-filename-regex=${includeFilenameRegex}`,
        objects[0],
        ...objects.slice(1).map((file) => `-object=${file}`),
      ],
      { env, stdio: ["ignore", fd, "pipe"], encoding: "utf8" },
    );
  } finally {
    closeSync(fd);
  }

  try {
    if (result.error) throw result.error;
    if (result.status !== 0) {
      throw new Error(`llvm-cov export exited ${result.status}: ${(result.stderr || "").trim()}`);
    }
    const content = readFileSync(tempOutput, "utf8");
    const hasRecord = content
      .split("\n")
      .some((line) => line.startsWith("SF:") && line.includes("/crates/no-mistakes/src/tests/"));
    if (!hasRecord) {
      throw new Error(
        `llvm-cov export produced no LCOV records under crates/no-mistakes/src/tests: ${outputPath}`,
      );
    }
    renameSync(tempOutput, resolvedOutput);
  } catch (error) {
    rmSync(tempOutput, { force: true });
    throw error;
  }
}

if (require.main === module) {
  try {
    exportTestsDirLcov(process.argv[2], process.argv[3], process.argv[4], process.argv[5]);
  } catch (error) {
    console.error(`Rust tests-dir LCOV export failed: ${error.message}`);
    process.exitCode = 1;
  }
}

module.exports = { exportTestsDirLcov };

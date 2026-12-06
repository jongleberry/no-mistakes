const { spawnSync } = require("node:child_process");
const {
  closeSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
} = require("node:fs");
const { basename, dirname, isAbsolute, join, relative, resolve, sep } = require("node:path");
const { tmpdir } = require("node:os");

function resolveLlvmTool(name, override) {
  if (override) {
    if (!existsSync(override)) throw new Error(`${name} does not exist: ${override}`);
    return override;
  }
  const sysroot = spawnSync("rustc", ["--print", "sysroot"], { encoding: "utf8" });
  const version = spawnSync("rustc", ["-vV"], { encoding: "utf8" });
  if (sysroot.status !== 0 || version.status !== 0) {
    throw new Error(`unable to locate rustup ${name} binary via rustc`);
  }
  const host = version.stdout.match(/^host: (.+)$/m)?.[1];
  if (!host) throw new Error("unable to determine rustc host target");
  const suffix = process.platform === "win32" ? ".exe" : "";
  const candidate = join(sysroot.stdout.trim(), "lib/rustlib", host, "bin", `${name}${suffix}`);
  if (!existsSync(candidate)) {
    throw new Error(`rustup ${name} binary is missing: ${candidate}`);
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

function runProfdataMerge(llvmProfdata, inputs, mergedProfile, env) {
  const result = spawnSync(llvmProfdata, ["merge", "-sparse", ...inputs, "-o", mergedProfile], {
    env,
    encoding: "utf8",
  });
  if (result.error) throw result.error;
  if (result.signal !== null) {
    throw new Error(`llvm-profdata merge terminated by signal ${result.signal}`);
  }
  return result;
}

function probeRawProfiles(llvmProfdata, inputs, env) {
  const valid = [];
  const corrupt = [];
  const probeDir = mkdtempSync(join(tmpdir(), "nm-profdata-probe-"));
  const probeProfile = join(probeDir, "probe.profdata");
  try {
    for (const file of inputs) {
      const probe = runProfdataMerge(llvmProfdata, [file], probeProfile, env);
      if (probe.status === 0) {
        valid.push(file);
      } else {
        const error = (probe.stderr || probe.stdout || `exit ${probe.status}`).trim();
        corrupt.push({ file, name: basename(file), size: statSync(file).size, error });
      }
    }
  } finally {
    rmSync(probeDir, { recursive: true, force: true });
  }
  return { valid, corrupt };
}

function mergeRawProfiles(target, mergedProfile, env = process.env, options = {}) {
  const inputs = readdirSync(target, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".profraw"))
    .map((entry) => join(target, entry.name))
    .sort();
  if (!inputs.length) throw new Error(`no raw Rust coverage profiles in ${target}`);
  const llvmProfdata = resolveLlvmTool("llvm-profdata", env.LLVM_PROFDATA);
  const result = runProfdataMerge(llvmProfdata, inputs, mergedProfile, env);
  if (result.status === 0) return { merged: inputs, corrupt: [] };

  const { valid, corrupt } = probeRawProfiles(llvmProfdata, inputs, env);
  if (corrupt.length === 0) {
    throw new Error(`llvm-profdata merge exited ${result.status}: ${(result.stderr || "").trim()}`);
  }
  options.onCorrupt?.(corrupt);
  const details = corrupt
    .map((entry) => `${entry.name} (${entry.size} bytes): ${entry.error}`)
    .join("; ");
  if (!options.allowPartialCorrupt || valid.length === 0) {
    throw new Error(
      `llvm-profdata merge failed (${corrupt.length}/${inputs.length} corrupt profile(s)): ${details}`,
    );
  }
  const retry = runProfdataMerge(llvmProfdata, valid, mergedProfile, env);
  if (retry.status !== 0) {
    throw new Error(`llvm-profdata merge exited ${retry.status}: ${(retry.stderr || "").trim()}`);
  }
  return { merged: valid, corrupt };
}

function exportLcov(targetDir, workspaceRoot, objectsJsonPath, outputPath, source, env, merge) {
  if (!targetDir || !workspaceRoot || !objectsJsonPath || !outputPath) {
    throw new Error(
      "usage: export-tests-dir-lcov.cjs [--scoped] <target-dir> <workspace-root> <objects-json> <output-lcov>",
    );
  }
  const resolvedTarget = resolve(targetDir);
  const resolvedWorkspace = resolve(workspaceRoot);
  const mergedProfile = join(resolvedTarget, `${basename(resolvedWorkspace)}.profdata`);
  if (merge) mergeRawProfiles(resolvedTarget, mergedProfile, env);
  const profileStat = statSync(mergedProfile, { throwIfNoEntry: false });
  if (!profileStat?.isFile()) {
    throw new Error(`merged Rust coverage profile is missing: ${mergedProfile}`);
  }
  if (profileStat.size === 0) {
    throw new Error(`merged Rust coverage profile is empty: ${mergedProfile}`);
  }

  const sourceDir = join(resolvedWorkspace, source);
  if (!statSync(sourceDir, { throwIfNoEntry: false })?.isDirectory()) {
    throw new Error(`Rust coverage source directory is missing: ${sourceDir}`);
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

  const llvmCov = resolveLlvmTool("llvm-cov", env.LLVM_COV);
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
      .some((line) => line.startsWith("SF:") && line.includes(`/${source}/`));
    if (!hasRecord) {
      throw new Error(`llvm-cov export produced no LCOV records under ${source}: ${outputPath}`);
    }
    renameSync(tempOutput, resolvedOutput);
  } catch (error) {
    rmSync(tempOutput, { force: true });
    throw error;
  }
}

function exportTestsDirLcov(targetDir, workspaceRoot, objects, output, env = process.env) {
  exportLcov(targetDir, workspaceRoot, objects, output, "crates/no-mistakes/src/tests", env, false);
}

function exportScopedLcov(targetDir, workspaceRoot, objects, output, env = process.env) {
  exportLcov(targetDir, workspaceRoot, objects, output, "crates", env, true);
}

if (require.main === module) {
  try {
    const [first, ...rest] = process.argv.slice(2);
    if (first === "--scoped") exportScopedLcov(...rest);
    else exportTestsDirLcov(first, ...rest);
  } catch (error) {
    console.error(`Rust LCOV export failed: ${error.message}`);
    process.exitCode = 1;
  }
}

module.exports = {
  escapeRegex,
  exportScopedLcov,
  exportTestsDirLcov,
  mergeRawProfiles,
  resolveLlvmTool,
};

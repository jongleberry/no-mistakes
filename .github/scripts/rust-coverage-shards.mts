import { isDeepStrictEqual, promisify } from "node:util";
import { execFile, spawnSync } from "node:child_process";
import { parseCoveragePackages } from "./rust-crate-scope.mts";
import { listedRunArgs } from "./rust-coverage-partition.mts";
import { createHash } from "node:crypto";
import {
  appendFileSync,
  closeSync,
  constants,
  copyFileSync,
  existsSync,
  linkSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  renameSync,
  openSync,
  readFileSync,
  realpathSync,
  readdirSync,
  readSync,
  writeFileSync,
  unlinkSync,
} from "node:fs";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

const archiveName = "rust-tests.tar.zst";
const readJson = (file) => JSON.parse(readFileSync(file, "utf8"));
const writeJson = (file, value) => writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
function digest(file) {
  const hash = createHash("sha256");
  const descriptor = openSync(file, "r");
  const buffer = Buffer.alloc(1024 * 1024);
  try {
    let count;
    while ((count = readSync(descriptor, buffer)) > 0) hash.update(buffer.subarray(0, count));
    return hash.digest("hex");
  } finally {
    closeSync(descriptor);
  }
}
function scope(env) {
  const workspace = env.GITHUB_WORKSPACE;
  const target = env.CARGO_LLVM_COV_TARGET_DIR;
  if (!workspace || !target || !env.GITHUB_SHA || basename(target) !== "target")
    throw new Error(
      "Set GITHUB_WORKSPACE, GITHUB_SHA and CARGO_LLVM_COV_TARGET_DIR ending in /target",
    );
  return { workspace: resolve(workspace), target: resolve(target), source: env.GITHUB_SHA };
}
function command(args, env) {
  const result = spawnSync("cargo", args, { env, stdio: "inherit" });
  if (result.error) throw result.error;
  return result.status ?? 1;
}
function checked(args, env, run) {
  const status = run(args, env);
  if (status !== 0) throw new Error(`cargo ${args.join(" ")} exited ${status}`);
}
function partition(index, total) {
  if (!/^[1-9]\d*$/.test(String(index)) || !/^[1-9]\d*$/.test(String(total)) || +index > +total)
    throw new Error("Expected a shard index and total with 1 <= index <= total");
  return `hash:${index}/${total}`;
}
const coverageTargets = new Map([
  ["all", ["--lib", "--bins", "--tests"]],
  ["lib", ["--lib"]],
  ["integration", ["--bins", "--test", "*"]],
]);

function coverageGroup(env) {
  const group = env.COVERAGE_GROUP || "all";
  if (!coverageTargets.has(group)) throw new Error(`Unknown coverage group: ${group}`);
  return group;
}

function coverageBundles(directory, env) {
  const groups = env.COVERAGE_SPLIT === "true" ? ["lib", "integration"] : ["all"];
  return groups.map((group) => {
    const directoryForGroup =
      group === "all" ? directory : join(directory, `rust-coverage-build-${group}`);
    return {
      directory: directoryForGroup,
      group,
      build: verify(directoryForGroup, { ...env, COVERAGE_GROUP: group }),
    };
  });
}

function archive(directory, env = process.env, run = command) {
  const identity = scope(env);
  const group = coverageGroup(env);
  if (resolve(env.CARGO_TARGET_DIR || ".") !== identity.target)
    throw new Error("Source cargo llvm-cov show-env --sh before archiving tests");
  const packages = parseCoveragePackages(env.COVERAGE_PACKAGES);
  const selection = packages ? packages.flatMap((name) => ["--package", name]) : ["--workspace"];
  console.log(`Rust coverage packages: ${packages?.join(", ") ?? "workspace"}`);
  mkdirSync(directory, { recursive: true });
  if (existsSync(identity.target)) {
    for (const name of readdirSync(identity.target).filter((name) =>
      /\.prof(raw|data)$/.test(name),
    )) {
      const file = join(identity.target, name);
      if (!lstatSync(file).isFile()) throw new Error(`Refusing nonregular profile: ${file}`);
      unlinkSync(file);
    }
  }
  checked(
    [
      "nextest",
      "archive",
      "--locked",
      ...selection,
      "--all-features",
      ...coverageTargets.get(group),
      "--config",
      "profile.dev.package.no-mistakes.codegen-units=64",
      "--config",
      "profile.test.package.no-mistakes.codegen-units=64",
      "--archive-file",
      join(directory, archiveName),
    ],
    env,
    run,
  );
  writeJson(join(directory, "build.json"), {
    ...identity,
    packages,
    ...(group !== "all" && { group }),
    archiveSha256: digest(join(directory, archiveName)),
  });
}
function verify(directory, env = process.env) {
  const identity = scope(env);
  const build = readJson(join(directory, "build.json"));
  for (const key of ["source", "workspace", "target"])
    if (identity[key] !== build[key])
      throw new Error(`Coverage archive ${key} mismatch: ${build[key]} != ${identity[key]}`);
  if ((build.group || "all") !== coverageGroup(env))
    throw new Error("Coverage archive group mismatch");
  if (digest(join(directory, archiveName)) !== build.archiveSha256)
    throw new Error("Coverage archive SHA-256 mismatch");
  return build;
}
function shard(
  directory,
  output,
  index,
  total,
  env = process.env,
  run = command,
  select = listedRunArgs,
) {
  const bucket = partition(index, total);
  const build = verify(directory, env);
  if (existsSync(output)) throw new Error(`Refusing to reuse shard output: ${output}`);
  mkdirSync(join(output, "profiles"), { recursive: true });
  mkdirSync(dirname(build.target), { recursive: true });
  const references = join(resolve(output), "references.txt");
  writeFileSync(references, "");
  const filtered = Boolean(build.group && env.CARGO_TEST_PLAN_FILTER?.trim());
  const started = Date.now();
  let status = 1;
  let empty = false;
  writeJson(join(output, "result.json"), {
    ...build,
    index: +index,
    total: +total,
    status,
    elapsedMs: 0,
  });
  try {
    const archiveFile = join(directory, archiveName);
    // Split archives already list every shard. Combined archives
    // only need one inventory check and keep their hash partitions.
    const selection =
      build.group || +index === 1
        ? select(archiveFile, build, index, total, env, bucket)
        : [
            "--archive-file",
            archiveFile,
            "--extract-to",
            dirname(build.target),
            "--workspace-remap",
            build.workspace,
            "--partition",
            bucket,
          ];
    if (selection === null) {
      status = 0;
      empty = true;
    } else {
      status = run(
        [
          "nextest",
          "run",
          ...selection,
          "--no-fail-fast",
          "--retries",
          "0",
          "--ignore-default-filter",
        ],
        {
          ...env,
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER: `bash ${join(import.meta.dirname, "libtest-argv-runner.sh")}`,
          INSTA_SNAPSHOT_REFERENCES_FILE: references,
          LLVM_PROFILE_FILE: join(resolve(output), "profiles", "no-mistakes-%9m.profraw"),
        },
      );
    }
  } finally {
    writeJson(join(output, "result.json"), {
      ...build,
      index: +index,
      total: +total,
      status,
      elapsedMs: Date.now() - started,
      ...(empty && { empty: true }),
      ...(filtered && { filteredPackages: ["no-mistakes"] }),
    });
  }
  return status;
}
function reportObjects(directory, metadata, env = process.env) {
  return writeReportObjects(verify(directory, env), [metadata], env);
}

async function extractReport(bundle, stage, env, run) {
  mkdirSync(stage);
  const { stdout } = await run(
    "cargo",
    [
      "nextest",
      "list",
      "--archive-file",
      join(bundle.directory, archiveName),
      "--extract-to",
      stage,
      "--workspace-remap",
      bundle.build.workspace,
      "--list-type",
      "binaries-only",
      "--message-format",
      "json",
    ],
    { env },
  );
  return JSON.parse(stdout);
}

function assembleReport(stages, target) {
  const files = new Map();
  for (const stage of stages) {
    const root = join(stage, "target");
    for (const entry of readdirSync(root, { recursive: true, withFileTypes: true })) {
      const path = join(entry.parentPath, entry.name);
      const name = relative(root, path);
      if (!entry.isDirectory() && !entry.isFile())
        throw new Error(`Unexpected archive entry: ${name}`);
      const previous = files.get(name);
      // Nextest embeds its own inventory in each archive. Both are checked separately.
      if (
        previous &&
        (previous.directory !== entry.isDirectory() ||
          (entry.isFile() &&
            name !== "nextest/binaries-metadata.json" &&
            digest(previous.path) !== digest(path)))
      )
        throw new Error(`Conflicting coverage archive entry: ${name}`);
      files.set(name, { path, directory: entry.isDirectory() });
    }
  }
  mkdirSync(target);
  for (const [name, file] of files) {
    const destination = join(target, name);
    if (file.directory) mkdirSync(destination, { recursive: true });
    else renameSync(file.path, destination);
  }
}

async function restoreSplitReport(directory, env = process.env, run = promisify(execFile)) {
  const bundles = coverageBundles(directory, env);
  const build = bundles[0].build;
  const parent = dirname(build.target);
  mkdirSync(parent, { recursive: true });
  const scratch = mkdtempSync(join(parent, "restore-"));
  try {
    const stages = bundles.map(({ group }) => join(scratch, group));
    const results = await Promise.allSettled(
      bundles.map((bundle, index) => extractReport(bundle, stages[index], env, run)),
    );
    const metadata = results.map((result) => {
      if (result.status === "rejected") throw result.reason;
      return result.value;
    });
    const testIds = new Set();
    for (const group of metadata) {
      for (const id of Object.keys(group["rust-binaries"] || {})) {
        if (testIds.has(id)) throw new Error(`Coverage archive has duplicate test binary ${id}`);
        testIds.add(id);
      }
    }
    assembleReport(stages, build.target);
    return writeReportObjects(build, metadata, env);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function writeReportObjects(build, metadata, env) {
  const previous = env.LLVM_COV_FLAGS || "";
  if (/[\r\n\0]/.test(previous) || /(^|\s)(@|--?(object|instr-profile)(=|\s|$))/.test(previous))
    throw new Error(
      "Conflicting LLVM_COV_FLAGS: object/profile overrides and response files are unsupported",
    );
  const binaries = metadata.flatMap((entry) => {
    if (entry["rust-build-meta"]?.["target-directory"] !== build.target)
      throw new Error("Coverage binary metadata target differs from the archive");
    const entries = Object.values(entry["rust-binaries"] || {});
    if (!entries.length) throw new Error("Coverage archive has no test binary objects");
    return entries;
  });
  const canonicalTarget = realpathSync(build.target);
  const validateBinary = (file, label) => {
    if (typeof file !== "string" || !isAbsolute(file) || /[\x00-\x1f\x7f]/.test(file))
      throw new Error(`Coverage ${label} binary must have an absolute regular path`);
    const inside = relative(canonicalTarget, realpathSync(file));
    if (
      !inside ||
      inside === ".." ||
      inside.startsWith(`..${sep}`) ||
      isAbsolute(inside) ||
      !lstatSync(file).isFile()
    )
      throw new Error(`Coverage ${label} binary is outside the target or is not regular: ${file}`);
    return file;
  };
  const objects = [
    ...new Set(binaries.map((binary) => validateBinary(binary["binary-path"], "test"))),
  ].sort();
  const nonTestObjects = [
    ...new Set(
      metadata.flatMap((entry) =>
        Object.values(entry["rust-build-meta"]?.["non-test-binaries"] || {})
          .flat()
          .filter((binary) => binary?.kind === "bin-exe")
          .map((binary) => {
            if (typeof binary.path !== "string" || /[\x00-\x1f\x7f]/.test(binary.path))
              throw new Error("Coverage non-test binary must have a valid path");
            return validateBinary(resolve(build.target, binary.path), "non-test");
          }),
      ),
    ),
  ].sort();
  const responseName = "target/llvm-cov/nextest-objects.rsp";
  const response = join(build.workspace, responseName);
  mkdirSync(dirname(response), { recursive: true });
  writeFileSync(
    response,
    `${objects.map((file) => JSON.stringify(`-object=${file}`)).join("\n")}\n`,
  );
  writeJson(join(dirname(response), "nextest-objects.json"), {
    objects,
    nonTestObjects,
    response: responseName,
  });
  return `LLVM_COV_FLAGS=${[previous, `@${responseName}`].filter(Boolean).join(" ")}`;
}
function collect(directory, input, total, env = process.env) {
  partition(1, total);
  const bundles = coverageBundles(directory, env);
  const { target } = bundles[0].build;
  mkdirSync(target, { recursive: true });
  if (readdirSync(target).some((name) => /\.prof(raw|data)$/.test(name)))
    throw new Error(
      "Coverage target already contains profile data; extract a fresh archive before collecting shards",
    );
  const errors = [];
  const filteredPackages = new Set();
  const references = [];
  const rows = [];
  const profiles = [];
  const shards = bundles.flatMap(({ group, build }) => {
    const count = group === "integration" ? (env.INTEGRATION_SHARDS ?? total) : total;
    partition(1, count);
    return Array.from({ length: +count }, (_, offset) => {
      const index = offset + 1;
      return { build, index, total: +count, id: group === "all" ? index : `${group}-${index}` };
    });
  });
  for (const { build, index, id, total } of shards) {
    const folder = join(input, `rust-coverage-shard-${id}`);
    try {
      const result = readJson(join(folder, "result.json"));
      for (const [key, expected] of Object.entries({ ...build, index, total: +total }))
        if (!isDeepStrictEqual(result[key], expected)) throw new Error(`${key} mismatch`);
      for (const pkg of result.filteredPackages || []) filteredPackages.add(pkg);
      const profilesDir = join(folder, "profiles");
      const raw = result.empty && !existsSync(profilesDir) ? [] : readdirSync(profilesDir).sort();
      for (const name of raw) {
        const file = join(folder, "profiles", name);
        const stat = lstatSync(file);
        if (!name.endsWith(".profraw") || !stat.isFile() || stat.size === 0)
          throw new Error(`Invalid raw profile: ${name}`);
        const destination = join(target, `shard-${id}-${name}`);
        if (existsSync(destination)) throw new Error(`Profile already exists: ${destination}`);
        profiles.push([file, destination]);
      }
      references.push(readFileSync(join(folder, "references.txt"), "utf8"));
      rows.push(`| ${id}/${total} | ${result.status} | ${raw.length} | ${result.elapsedMs} |`);
      if (result.status !== 0) errors.push(`Shard ${id} exited ${result.status}`);
      if (raw.length === 0 && !result.empty) errors.push(`Shard ${id} produced no raw profiles`);
    } catch (error) {
      errors.push(`Shard ${id}: ${error.message}`);
    }
  }
  for (const [source, destination] of profiles) {
    try {
      linkSync(source, destination);
    } catch (error) {
      if (error.code !== "EXDEV") throw error;
      copyFileSync(source, destination, constants.COPYFILE_EXCL);
    }
  }
  writeFileSync(join(input, "references.txt"), references.join("\n"));
  if (filteredPackages.size > 0) {
    writeJson(join(input, "filtered-packages.json"), [...filteredPackages].sort());
  }
  const summary = `## Rust coverage shards\n\n| Shard | Exit | Profiles | Milliseconds |\n| --- | --- | --- | --- |\n${rows.join("\n")}\n\n${errors.join("\n")}\n`;
  writeFileSync(join(input, "summary.md"), summary);
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, summary);
  if (errors.length) throw new Error(errors.join("\n"));
}
if (import.meta.main) {
  try {
    const [mode, ...args] = process.argv.slice(2);
    const arity = {
      archive: 1,
      verify: 1,
      "restore-split": 1,
      shard: 4,
      collect: 3,
      "report-objects": 2,
    };
    if (args.length !== arity[mode])
      throw new Error(
        "Usage: rust-coverage-shards.mts archive <bundle> | verify <bundle> | shard <bundle> <output> <index> <total> | collect <bundle> <input> <total> | report-objects <bundle> <binaries-json> | restore-split <bundles>",
      );
    const result =
      mode === "report-objects"
        ? reportObjects(args[0], readJson(args[1]))
        : await { archive, verify, shard, collect, "restore-split": restoreSplitReport }[mode](
            ...args,
          );
    if (typeof result === "string") console.log(result);
    if (typeof result === "number") process.exitCode = result;
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
export { archive, verify, shard, collect, partition, reportObjects, restoreSplitReport };

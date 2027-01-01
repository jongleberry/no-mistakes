import { once } from "node:events";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, mkdirSync, openSync, readFileSync, readSync, writeFileSync } from "node:fs";
import { lstat, readdir, rm } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { stripVTControlCharacters } from "node:util";
import timings from "./fixtures/rust-coverage-timings.json" with { type: "json" };
import { filterArgs, shards } from "./rust-coverage-partition.mts";
import { parseCoveragePackages } from "./rust-crate-scope.mts";
import { hasTestTargets, packageArgs } from "./rust-package-args.mts";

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
  const target = env.CARGO_TARGET_DIR;
  if (!workspace || !target || !env.GITHUB_SHA || basename(target) !== "target")
    throw new Error("Set GITHUB_WORKSPACE, GITHUB_SHA and CARGO_TARGET_DIR ending in /target");
  return { workspace: resolve(workspace), target: resolve(target), source: env.GITHUB_SHA };
}

const groupTargets = new Map([
  ["all", ["--lib", "--bins", "--tests"]],
  ["lib", ["--lib"]],
  ["integration", ["--bins", "--test", "*"]],
]);

function mergeQueueGroup(env) {
  const group = env.MERGE_QUEUE_GROUP || "all";
  if (!groupTargets.has(group)) throw new Error(`Unknown merge-queue group: ${group}`);
  return group;
}

function partitionBounds(index, total) {
  if (!/^[1-9]\d*$/.test(String(index)) || !/^[1-9]\d*$/.test(String(total)) || +index > +total)
    throw new Error("Expected a shard index and total with 1 <= index <= total");
}

function command(args, env, stdout = "inherit") {
  const result = spawnSync("cargo", args, { env, stdio: ["inherit", stdout, "inherit"] });
  if (result.error) throw result.error;
  return result.status ?? 1;
}

function captureCargo(args, env) {
  const result = spawnSync("cargo", args, {
    env,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0)
    throw new Error(`cargo ${args.join(" ")} exited ${result.status}: ${result.stderr || ""}`);
  return result.stdout;
}

function checked(args, env, run, stdout) {
  const status = run(args, env, stdout);
  if (status !== 0) throw new Error(`cargo ${args.join(" ")} exited ${status}`);
}

function resolveSelection(group, env, loadMetadata) {
  const fullWorkspace = env.MERGE_QUEUE_FULL_WORKSPACE === "true" || group === "all";
  if (fullWorkspace) {
    return { selection: ["--workspace"], targets: groupTargets.get(group), empty: false };
  }
  const packages = parseCoveragePackages(env.COVERAGE_PACKAGES);
  if (!packages) {
    return { selection: ["--workspace"], targets: groupTargets.get(group), empty: false };
  }
  let cached;
  const metadata = () => (cached ??= loadMetadata());
  const selection = packageArgs(env.COVERAGE_PACKAGES, {
    integration: group === "integration",
    metadata,
  });
  if (selection.length === 0) {
    return { selection: [], targets: [], empty: true };
  }
  const targets =
    group === "integration"
      ? hasTestTargets(env.COVERAGE_PACKAGES, metadata)
        ? ["--bins", "--test", "*"]
        : ["--bins"]
      : ["--lib"];
  return { selection, targets, empty: false };
}

function codegenOverrides() {
  return [
    // Omit repeated static symbol tables at link time. Panic locations live in the code.
    "--config",
    'profile.test.strip="symbols"',
    "--config",
    "profile.dev.package.no-mistakes-core.codegen-units=64",
    "--config",
    "profile.test.package.no-mistakes-core.codegen-units=64",
    "--config",
    'profile.dev.package."*".opt-level=2',
    "--config",
    'profile.test.package."*".opt-level=2',
  ];
}

function archive(directory, env = process.env, run = command, runStdout = captureCargo) {
  const identity = scope(env);
  const group = mergeQueueGroup(env);
  const { selection, targets, empty } = resolveSelection(group, env, () =>
    JSON.parse(runStdout(["metadata", "--no-deps", "--format-version", "1"], env)),
  );
  mkdirSync(directory, { recursive: true });
  if (env.MERGE_QUEUE_WARM_ONLY === "true") {
    // Both invocations share one file, so the cache prune keeps the units of either group.
    const messages = openSync(join(directory, "cargo-messages.jsonl"), "w");
    for (const warmTargets of [groupTargets.get("lib"), groupTargets.get("integration")]) {
      checked(
        [
          "nextest",
          "run",
          "--profile",
          "ci",
          "--locked",
          "--workspace",
          "--all-features",
          ...warmTargets,
          "--no-run",
          "--cargo-message-format",
          "json-render-diagnostics",
          ...codegenOverrides(),
        ],
        env,
        run,
        messages,
      );
    }
    closeSync(messages);
    writeJson(join(directory, "build.json"), { ...identity, group, empty: true, warmOnly: true });
    return;
  }
  if (empty) {
    writeJson(join(directory, "build.json"), { ...identity, group, empty: true });
    return;
  }
  const archiveFile = join(directory, archiveName);
  checked(
    [
      "nextest",
      "archive",
      "--profile",
      "ci",
      "--locked",
      ...selection,
      "--all-features",
      ...targets,
      ...codegenOverrides(),
      "--archive-file",
      archiveFile,
    ],
    env,
    run,
  );
  writeJson(join(directory, "build.json"), {
    ...identity,
    group,
    empty: false,
    archiveSha256: digest(archiveFile),
  });
}

function verify(directory, env = process.env) {
  const identity = scope(env);
  const build = readJson(join(directory, "build.json"));
  for (const key of ["source", "workspace", "target"]) {
    if (identity[key] !== build[key])
      throw new Error(`Merge-queue archive ${key} mismatch: ${build[key]} != ${identity[key]}`);
  }
  if (build.group !== mergeQueueGroup(env))
    throw new Error(
      `Merge-queue archive group mismatch: ${build.group} != ${mergeQueueGroup(env)}`,
    );
  if (!build.empty && digest(join(directory, archiveName)) !== build.archiveSha256)
    throw new Error("Merge-queue archive SHA-256 mismatch");
  return build;
}

function weightedPartition(inventory, index, total, group) {
  partitionBounds(index, total);
  const activeCount = Object.values(inventory["rust-suites"] || {}).reduce(
    (sum, suite) =>
      sum + Object.values(suite.testcases || {}).filter((test) => !test.ignored).length,
    0,
  );
  if (activeCount === 0 || +index > activeCount) {
    return { cost: 0, cases: [] };
  }
  const bucketCount = Math.min(activeCount, +total);
  const weights = timings[group] || {};
  const fallback = group === "lib" ? 40 : 250;
  return shards(inventory, bucketCount, weights, fallback)[+index - 1];
}

function signalGroup(pid, signal) {
  spawnSync("kill", [`-${signal}`, "--", String(-pid)], { timeout: 2000 });
}

// Linux queue runners extract the archive and launch libtest children under cargo.
// Snapshot executable names before killing the whole group, even if nextest is silent.
function listingProcesses(pid, stderr) {
  const result = spawnSync("ps", ["-ww", "-s", String(pid), "-o", "args="], {
    encoding: "utf8",
    timeout: 2000,
  });
  return listingStatus(stderr, result.stdout);
}

// nextest colors both archive milestones in CI. Inspect complete stderr so a
// chunk boundary cannot hide the transition, even between short-lived children.
function listingStatus(stderr, snapshot) {
  const diagnostics = stripVTControlCharacters(stderr);
  // ps brackets the name of a process that has no command line, such as one that is exiting.
  const processes =
    snapshot
      ?.trim()
      .split("\n")
      .filter((line) => line && !line.trim().startsWith("[")) ?? [];
  const names = processes.map((line) => {
    const [executable, script] = line.trim().split(/\s+/);
    const name = basename(executable === "bash" && script ? script : executable);
    return /(?:^|\s)--list(?:\s|$)/.test(line) ? name + " --list" : name;
  });
  let phase = "startup";
  if (/^\s*Extracting\s/m.test(diagnostics)) phase = "archive extraction";
  if (/^\s*Extracted\s/m.test(diagnostics) || names.some((name) => name.endsWith(" --list"))) {
    phase = "test discovery";
  }
  return phase + "; processes: " + (names.join(", ") || "unavailable");
}

// The run page shows an annotation, so a hang stays visible when the second start succeeds. The
// line break ends a line that a stopped nextest left open.
function annotate(message, log = process.stderr) {
  log.write(`\n::warning::${message}\n`);
}

const DEFAULT_LIST_STALL_MS = 60_000;
const DEFAULT_LIST_MAX_MS = 2 * 60_000;
const DEFAULT_LIST_POLL_MS = 10_000;

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KiB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MiB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GiB`;
}

function extractedTarget(args) {
  const index = args.indexOf("--extract-to");
  return index === -1 ? null : join(args[index + 1], "target");
}

function listingLimits(limits) {
  if (typeof limits === "number") {
    return {
      stallMs: limits,
      maxMs: limits * 3,
      pollMs: Math.min(DEFAULT_LIST_POLL_MS, Math.max(10, Math.floor(limits / 4))),
    };
  }
  const stallMs = limits.stallMs ?? DEFAULT_LIST_STALL_MS;
  const maxMs = limits.maxMs ?? DEFAULT_LIST_MAX_MS;
  const pollMs =
    limits.pollMs ?? Math.min(DEFAULT_LIST_POLL_MS, Math.max(10, Math.floor(stallMs / 4)));
  return { stallMs, maxMs, pollMs };
}

async function ignoreMissing(promise, fallback) {
  try {
    return await promise;
  } catch (error) {
    if (error?.code === "ENOENT") return fallback;
    throw error;
  }
}

async function measureExtracted(directory) {
  let bytes = 0;
  let newest = null;
  const stack = [directory];
  while (stack.length > 0) {
    const current = stack.pop();
    const entries = await ignoreMissing(readdir(current, { withFileTypes: true }), []);
    for (const entry of entries) {
      const fullPath = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(fullPath);
        continue;
      }
      if (!entry.isFile()) continue;
      const stats = await ignoreMissing(lstat(fullPath), null);
      if (!stats) continue;
      bytes += stats.size;
      if (!newest || stats.mtimeMs >= newest.mtimeMs) {
        newest = { path: fullPath, size: stats.size, mtimeMs: stats.mtimeMs };
      }
    }
  }
  return { bytes, newest };
}

// Track extracted size without walking target/ every second: check the newest file
// with a single lstat first, and only walk the extraction tree when that file stops growing
// or when taking an exact measurement at timeout.
function createExtractionTracker(extractDir) {
  let bytes = 0;
  let lastGrowthAt = null;
  let watched = null;
  return {
    async sample(now, exact = false) {
      if (!extractDir) return false;
      if (!exact && watched) {
        const stats = await ignoreMissing(lstat(watched.path), null);
        if (stats && stats.size > watched.size) {
          bytes += stats.size - watched.size;
          watched = { path: watched.path, size: stats.size, mtimeMs: stats.mtimeMs };
          lastGrowthAt = now;
          return true;
        }
      }
      const measured = await measureExtracted(extractDir);
      watched = measured.newest;
      if (measured.bytes > bytes) {
        bytes = measured.bytes;
        lastGrowthAt = now;
        return true;
      }
      bytes = measured.bytes;
      return false;
    },
    summary(now) {
      const age =
        lastGrowthAt === null
          ? "never grew"
          : `last grew ${Math.max(0, Math.round(now - lastGrowthAt))} ms ago`;
      return `extracted ${formatBytes(bytes)}, ${age}`;
    },
  };
}

async function resetExtractDir(extractDir) {
  if (!extractDir) return;
  await rm(extractDir, { recursive: true, force: true });
}

async function attemptListing(args, env, { stallMs, maxMs, pollMs }, log) {
  const start = performance.now();
  const tracker = createExtractionTracker(extractedTarget(args));
  const child = spawn("cargo", args, { env, detached: true, stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  let lastOutputAt = start;
  let lastGrowthAt = 0;
  let closed = false;
  let progressError;
  let stuck;
  let timer;
  child.stdout.setEncoding("utf8").on("data", (chunk) => {
    if (chunk.length > 0) lastOutputAt = performance.now();
    stdout += chunk;
  });
  child.stderr.setEncoding("utf8").on("data", (chunk) => {
    if (chunk.length > 0) lastOutputAt = performance.now();
    log.write(chunk);
    stderr += chunk;
  });
  const abortListing = (reason, now) => {
    if (closed || stuck) return;
    stuck = `${listingProcesses(child.pid, stderr)}; ${tracker.summary(now)}; ${reason}`;
    stopListing();
  };
  const stopListing = () => {
    // A child outside the group must not keep the listing pipes open indefinitely.
    child.stdout.destroy();
    child.stderr.destroy();
    signalGroup(child.pid, "KILL");
    child.kill("SIGKILL");
  };
  const scheduleNext = (now) => {
    const remainingMax = maxMs - (now - start);
    const remainingStall = stallMs - (now - Math.max(lastOutputAt, lastGrowthAt));
    const waitMs = Math.max(1, Math.min(pollMs, remainingMax, remainingStall));
    timer = setTimeout(() => {
      void checkProgress().catch((error) => {
        if (closed || stuck) return;
        progressError = new Error(`cargo nextest list progress check failed: ${error.message}`, {
          cause: error,
        });
        stopListing();
      });
    }, waitMs);
  };
  const checkProgress = async () => {
    if (closed || stuck) return;
    const now = performance.now();
    const hitLimit = now - start >= maxMs;
    const grew = await tracker.sample(now, hitLimit);
    if (closed || stuck) return;
    const checkedAt = performance.now();
    if (grew) lastGrowthAt = checkedAt;
    if (hitLimit || checkedAt - start >= maxMs) {
      if (!hitLimit) await tracker.sample(checkedAt, true);
      if (closed || stuck) return;
      abortListing(`reached ${maxMs} ms limit`, checkedAt);
      return;
    }
    const idleMs = checkedAt - Math.max(lastOutputAt, lastGrowthAt);
    if (idleMs >= stallMs) {
      abortListing(`no progress for ${Math.round(idleMs)} ms`, checkedAt);
      return;
    }
    scheduleNext(checkedAt);
  };
  scheduleNext(start);
  try {
    const [code, signal] = await once(child, "close");
    if (progressError) throw progressError;
    const elapsed = Math.round(performance.now() - start);
    if (stuck)
      return { hang: `cargo nextest list timed out after ${elapsed} ms (${stuck})`, stderr };
    if (code !== 0)
      throw new Error(`cargo nextest list exited ${code ?? signal}: ${stderr.trim()}`);
    return { stdout };
  } finally {
    closed = true;
    clearTimeout(timer);
  }
}

// nextest can hang here in the same way as before its first test (nextest-rs/nextest#3444).
// Listing runs no test, so one more start hides no failure. Limit idle time without progress
// (60s, matching normal hang detection) plus a hard 2-minute per-attempt cap so a slow disk
// finishes while a stuck or runaway listing still fails well inside the 15-minute step.
async function listCargo(args, env, limits = {}, log = process.stderr) {
  const resolved = listingLimits(limits);
  const first = await attemptListing(args, env, resolved, log);
  if (!first.hang) return first.stdout;
  annotate(`${first.hang}; starting it once more`, log);
  await resetExtractDir(extractedTarget(args));
  const second = await attemptListing(args, env, resolved, log);
  if (second.hang)
    throw new Error(`${second.hang}, for the second time\nstderr: ${second.stderr.trim()}`);
  return second.stdout;
}

// The lines that nextest prints before its first test. Any other line counts as a started test,
// also one that a later nextest adds, so that a doubt never repeats a test.
const beforeFirstTest = /^\s*(?:(?:info|warning):.*)?$/;

async function diagnose(pid, env) {
  const stacks = spawn("bash", [join(import.meta.dirname, "nextest-stacks.sh"), String(pid)], {
    env,
    stdio: ["ignore", "inherit", "inherit"],
    timeout: 30_000,
    killSignal: "SIGKILL",
  });
  const [code, signal] = await once(stacks, "exit").catch((error) => [error]);
  if (code !== 0) console.error("Incomplete nextest diagnostics", signal ?? code);
}

async function attemptNextest(args, env, startMs, delayMs) {
  const child = spawn("cargo", args, {
    env,
    detached: true,
    stdio: ["ignore", "inherit", "pipe"],
  });
  let started = false;
  let stopped = false;
  let partialLine = "";
  child.stderr.setEncoding("utf8").on("data", (chunk) => {
    process.stderr.write(chunk);
    if (started) return;
    const lines = (partialLine + chunk).split("\n");
    partialLine = lines.pop();
    started = lines.some((line) => !beforeFirstTest.test(stripVTControlCharacters(line)));
  });
  const startTimer = setTimeout(async () => {
    if (started) return;
    console.error(
      `cargo nextest run started no test within ${startMs} ms; collecting process tree and thread stacks`,
    );
    await diagnose(child.pid, env);
    // The first test can start while the diagnosis runs.
    if (started || child.exitCode !== null) return;
    stopped = true;
    signalGroup(child.pid, "KILL");
  }, startMs);
  const activeTimer = setTimeout(() => {
    console.error("cargo nextest run still active; collecting process tree and thread stacks");
    void diagnose(child.pid, env);
  }, delayMs);
  // A detached group gets neither Ctrl-C nor the signal of a cancelled step.
  const forward = (signal) => {
    signalGroup(child.pid, signal.slice(3));
    process.kill(process.pid, signal);
  };
  process.once("SIGINT", forward).once("SIGTERM", forward);
  try {
    const closed = new Promise((done) => child.once("close", done));
    const [code] = await once(child, "exit");
    // A process that outlives nextest can keep its stderr open.
    await Promise.race([closed, delay(5000, undefined, { ref: false })]);
    child.stderr.destroy();
    return { code: code ?? 1, repeat: stopped && !started && code === null };
  } finally {
    clearTimeout(startTimer);
    clearTimeout(activeTimer);
    process.off("SIGINT", forward).off("SIGTERM", forward);
  }
}

// A normal run starts its first test within a second. nextest can hang before that, while it lists
// the tests (nextest-rs/nextest#3444). No test ran then, so one more start hides no failure.
// Budget 240s for two listings, 95s for a failed start (60s + 30s diagnosis + 5s drain),
// then 480s from restart plus 30s for stacks. That leaves 55s of the 900s step for overhead.
export async function runNextest(
  args,
  env,
  { startMs = 60_000, delayMs = 8 * 60_000 }: { startMs?: number; delayMs?: number } = {},
) {
  const first = await attemptNextest(args, env, startMs, delayMs);
  if (!first.repeat) return first.code;
  annotate("Stopped cargo nextest run before its first test; starting it once more");
  const second = await attemptNextest(args, env, startMs, delayMs);
  if (second.repeat) console.error("cargo nextest run hung twice before its first test");
  return second.code;
}

async function shard(
  directory,
  index,
  total,
  env = process.env,
  run = runNextest,
  runStdout = listCargo,
) {
  partitionBounds(index, total);
  const build = verify(directory, env);
  if (build.empty) {
    console.log("No selected package has a bin or integration test target; nothing to run.");
    return 0;
  }
  mkdirSync(dirname(build.target), { recursive: true });
  const archiveFile = join(directory, archiveName);
  const listArgs = [
    "nextest",
    "list",
    "--archive-file",
    archiveFile,
    "--extract-to",
    dirname(build.target),
    "--extract-overwrite",
    "--workspace-remap",
    build.workspace,
    "--ignore-default-filter",
    "--message-format",
    "json",
  ];
  const label = `Merge-queue ${build.group} shard ${index}/${total}`;
  console.error(`${label}: starting cargo nextest list (archive extraction and discovery)`);
  const listed = await runStdout(listArgs, env);
  console.error(`${label}: cargo nextest list finished, partitioning tests`);
  const inventory = JSON.parse(listed);
  const plan = weightedPartition(inventory, +index, +total, build.group);
  if (plan.cases.length === 0) {
    console.log("Merge-queue shard has no assigned tests; nothing to run.");
    return 0;
  }
  console.log(`Merge-queue shard estimated ${plan.cost} ms across ${plan.cases.length} tests`);
  console.error(`${label}: starting cargo nextest run`);
  return run(
    [
      "nextest",
      "run",
      "--profile",
      "ci",
      "--binaries-metadata",
      join(build.target, "nextest/binaries-metadata.json"),
      "--cargo-metadata",
      join(build.target, "nextest/cargo-metadata.json"),
      "--workspace-remap",
      build.workspace,
      "--target-dir-remap",
      build.target,
      "--no-fail-fast",
      "--retries",
      "0",
      "--no-tests",
      "pass",
      "--ignore-default-filter",
      ...filterArgs(plan.cases),
    ],
    {
      ...env,
      CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER: `bash ${join(import.meta.dirname, "libtest-argv-runner.sh")}`,
    },
  );
}

function dispatch([mode, ...args], handlers) {
  switch (mode) {
    case "archive":
      if (args.length === 1) return handlers.archive(args[0]);
      break;
    case "verify":
      if (args.length === 1) return handlers.verify(args[0]);
      break;
    case "shard":
      if (args.length === 3) return handlers.shard(args[0], args[1], args[2]);
      break;
  }
  throw new Error(
    "Usage: rust-merge-queue-shards.mts archive <bundle> | verify <bundle> | shard <bundle> <index> <total>",
  );
}

async function main(argv = process.argv.slice(2), handlers = { archive, verify, shard }) {
  try {
    const result = await dispatch(argv, handlers);
    return typeof result === "number" ? result : 0;
  } catch (error) {
    console.error(error.message);
    return 1;
  }
}

if (import.meta.main) {
  process.exitCode = await main();
}

export {
  formatBytes,
  listingStatus,
  listCargo,
  archive,
  captureCargo,
  command,
  main,
  resolveSelection,
  shard,
  verify,
  weightedPartition,
};

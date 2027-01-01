import { spawn, spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import fs, { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { once } from "node:events";
import { tmpdir } from "node:os";
import path from "node:path";
import { test as nodeTest } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
const test = globalThis.test ?? nodeTest;
import {
  archive,
  formatBytes,
  listCargo,
  listingStatus,
  captureCargo,
  command,
  main,
  resolveSelection,
  shard,
  verify,
  weightedPartition,
} from "./rust-merge-queue-shards.mts";

function baseEnv(root, overrides = {}) {
  return {
    GITHUB_WORKSPACE: root,
    GITHUB_SHA: "a".repeat(40),
    CARGO_TARGET_DIR: path.join(root, "target/merge-queue/target"),
    MERGE_QUEUE_GROUP: "lib",
    COVERAGE_PACKAGES: "null",
    ...overrides,
  };
}

function createWatchdogSignal() {
  const directory = mkdtempSync(path.join(tmpdir(), "nextest-watchdog-"));
  const fifo = path.join(directory, "signal.fifo");
  const created = spawnSync("mkfifo", [fifo]);
  if (created.error) throw created.error;
  if (created.status !== 0) throw new Error(`mkfifo exited ${created.status}: ${created.stderr}`);
  const reader = fs.openSync(fifo, fs.constants.O_RDONLY | fs.constants.O_NONBLOCK);
  return { directory, fifo, reader };
}

function closeWatchdogSignal(signal) {
  writeFileSync(signal.fifo, "release\n");
  fs.closeSync(signal.reader);
  rmSync(signal.directory, { recursive: true, force: true });
}

function nextestFixtureArgs(limits) {
  return [
    "--input-type=module",
    "-e",
    `import { runNextest } from "./rust-merge-queue-shards.mts";
     process.exitCode = await runNextest(["nextest", "run"], process.env, ${JSON.stringify(limits)});`,
  ];
}

function runNextestFixture(limits, overrides) {
  return spawnSync(process.execPath, nextestFixtureArgs(limits), {
    cwd: import.meta.dirname,
    encoding: "utf8",
    timeout: 15_000,
    env: { ...process.env, ...overrides },
  });
}

function stalledStarts(stalls) {
  const directory = mkdtempSync(path.join(tmpdir(), "nextest-stalled-"));
  const starts = path.join(directory, "starts");
  const lines = (file) => (existsSync(file) ? readFileSync(file, "utf8").trim().split("\n") : []);
  return {
    env: {
      PATH: `${import.meta.dirname}/fixtures/nextest-run-stalled:${process.env.PATH}`,
      NEXTEST_STARTS: starts,
      NEXTEST_STALLS: String(stalls),
    },
    count: () => lines(starts).length,
    listings: () => lines(`${starts}.listing`).filter(Boolean).map(Number),
    remove: () => rmSync(directory, { recursive: true, force: true }),
  };
}

function isRunning(pid) {
  try {
    return process.kill(pid, 0);
  } catch (error) {
    if (error.code === "ESRCH") return false;
    throw error;
  }
}

async function waitFor(condition, what) {
  const deadline = performance.now() + 10_000;
  while (!condition()) {
    if (performance.now() > deadline) throw new Error(`Timed out waiting until ${what}`);
    await delay(20);
  }
}

function assertWatchdogCompleted(result) {
  if (!result.error) return;
  throw new Error("watchdog did not release the cargo fixture before the runner deadline", {
    cause: result.error,
  });
}

test("resolveSelection narrows selected packages and integration targets cleanly", () => {
  const metadata = {
    packages: [
      { name: "pkg-lib-only", targets: [{ kind: ["lib"] }] },
      { name: "pkg-with-test", targets: [{ kind: ["lib"] }, { kind: ["test"] }] },
      { name: "pkg-with-bin", targets: [{ kind: ["bin"] }] },
    ],
  };

  assert.deepEqual(
    resolveSelection("lib", { COVERAGE_PACKAGES: "null" }, () => metadata),
    {
      selection: ["--workspace"],
      targets: ["--lib"],
      empty: false,
    },
  );

  assert.deepEqual(
    resolveSelection(
      "integration",
      { MERGE_QUEUE_FULL_WORKSPACE: "true", COVERAGE_PACKAGES: '["pkg-lib-only"]' },
      () => metadata,
    ),
    {
      selection: ["--workspace"],
      targets: ["--bins", "--test", "*"],
      empty: false,
    },
  );

  assert.deepEqual(
    resolveSelection("integration", { COVERAGE_PACKAGES: '["pkg-lib-only"]' }, () => metadata),
    { selection: [], targets: [], empty: true },
  );

  assert.deepEqual(
    resolveSelection("integration", { COVERAGE_PACKAGES: '["pkg-with-bin"]' }, () => metadata),
    { selection: ["-p", "pkg-with-bin"], targets: ["--bins"], empty: false },
  );

  assert.deepEqual(
    resolveSelection("integration", { COVERAGE_PACKAGES: '["pkg-with-test"]' }, () => metadata),
    { selection: ["-p", "pkg-with-test"], targets: ["--bins", "--test", "*"], empty: false },
  );
});

test("archive writes verified bundle metadata and supports warm-only and empty selections", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-shards-"));
  try {
    const warmDir = path.join(root, "warm");
    const calls = [];
    archive(
      warmDir,
      baseEnv(root, { MERGE_QUEUE_GROUP: "all", MERGE_QUEUE_WARM_ONLY: "true" }),
      (args, _env, stdout) => {
        calls.push(args);
        writeFileSync(stdout, `${calls.length}\n`);
        return 0;
      },
    );
    assert.equal(calls.length, 2);
    for (const call of calls) {
      assert.ok(call.includes('profile.test.strip="symbols"'));
      assert.equal(call[call.indexOf("--cargo-message-format") + 1], "json-render-diagnostics");
    }
    assert.equal(readFileSync(path.join(warmDir, "cargo-messages.jsonl"), "utf8"), "1\n2\n");
    assert.ok(calls[0].includes("--lib"));
    assert.ok(calls[0].includes("--no-run"));
    assert.ok(calls[0].includes("profile.test.package.no-mistakes-core.codegen-units=64"));
    assert.ok(calls[0].includes('profile.dev.package."*".opt-level=2'));
    assert.ok(calls[0].includes('profile.test.package."*".opt-level=2'));
    assert.ok(calls[1].includes("--bins"));
    assert.ok(calls[1].includes("--no-run"));
    const warmBuild = JSON.parse(readFileSync(path.join(warmDir, "build.json"), "utf8"));
    assert.equal(warmBuild.warmOnly, true);
    assert.equal(warmBuild.empty, true);

    const emptyDir = path.join(root, "empty");
    const emptyMeta = { packages: [{ name: "pkg-lib-only", targets: [{ kind: ["lib"] }] }] };
    archive(
      emptyDir,
      baseEnv(root, {
        MERGE_QUEUE_GROUP: "integration",
        COVERAGE_PACKAGES: '["pkg-lib-only"]',
      }),
      () => {
        throw new Error("should not invoke cargo archive for empty integration selection");
      },
      () => JSON.stringify(emptyMeta),
    );
    const verifiedEmpty = verify(emptyDir, baseEnv(root, { MERGE_QUEUE_GROUP: "integration" }));
    assert.equal(verifiedEmpty.empty, true);
    assert.equal(
      await shard(emptyDir, "1", "4", baseEnv(root, { MERGE_QUEUE_GROUP: "integration" })),
      0,
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("archive, verify, weightedPartition, and shard run weighted filtersets and guard mismatches", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-run-"));
  try {
    const bundle = path.join(root, "bundle");
    const env = baseEnv(root, { MERGE_QUEUE_GROUP: "integration" });
    const invocations = [];
    archive(bundle, env, (args) => {
      invocations.push(args);
      const archiveFlag = args.indexOf("--archive-file");
      writeFileSync(args[archiveFlag + 1], "fake-zst-payload");
      return 0;
    });
    assert.equal(invocations.length, 1);
    assert.ok(invocations[0].includes("archive"));
    assert.ok(invocations[0].includes('profile.test.strip="symbols"'));
    const build = verify(bundle, env);
    assert.equal(build.empty, false);
    assert.ok(build.archiveSha256);
    const cli = spawnSync(
      process.execPath,
      [path.join(import.meta.dirname, "rust-merge-queue-shards.mts"), "shard", bundle, "1", "4"],
      {
        env: {
          ...process.env,
          ...env,
          PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
        },
        encoding: "utf8",
      },
    );
    assert.equal(cli.status, 0, cli.stderr);
    assert.match(
      cli.stderr,
      /integration shard 1\/4: starting cargo nextest list.*\nextracting archive\n.*list finished/,
    );
    assert.doesNotMatch(cli.stdout, /rust-suites/);

    const inventory = {
      "rust-suites": {
        "no-mistakes::suite_cli_rules": {
          testcases: {
            "a::one": { ignored: false },
            "b::two": { ignored: false },
            "c::skip": { ignored: true },
          },
        },
      },
    };
    const p1 = weightedPartition(inventory, 1, 4, "integration");
    const p2 = weightedPartition(inventory, 2, 4, "integration");
    const p3 = weightedPartition(inventory, 3, 4, "integration");
    assert.equal(p1.cases.length, 1);
    assert.equal(p2.cases.length, 1);
    assert.equal(p3.cases.length, 0);

    rmSync(path.join(root, "target"), { recursive: true, force: true });
    const shardRuns = [];
    const run = Promise.withResolvers();
    const started = Promise.withResolvers();
    const status1 = shard(
      bundle,
      "1",
      "4",
      env,
      (args, runEnv) => {
        shardRuns.push({ args, runner: runEnv.CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER });
        started.resolve();
        return run.promise;
      },
      (listArgs) => {
        assert.equal(existsSync(path.dirname(env.CARGO_TARGET_DIR)), true);
        assert.ok(listArgs.includes("--extract-overwrite"));
        return JSON.stringify(inventory);
      },
    );
    const runnerStartDeadlineMs = 2_000;
    let timer;
    const deadline = new Promise((_, reject) => {
      timer = setTimeout(() => {
        reject(new Error(`Shard runner did not start within ${runnerStartDeadlineMs} ms`));
      }, runnerStartDeadlineMs);
    });
    try {
      await Promise.race([started.promise, deadline]);
    } finally {
      clearTimeout(timer);
    }
    const args = shardRuns[0].args;
    assert.equal(args[args.indexOf("--retries") + 1], "0");
    run.resolve(5);
    assert.equal(await status1, 5);
    assert.equal(shardRuns.length, 1);
    assert.ok(shardRuns[0].args.includes("--filterset"));
    assert.match(shardRuns[0].runner, /libtest-argv-runner\.sh$/);

    const status3 = await shard(
      bundle,
      "3",
      "4",
      env,
      () => {
        throw new Error("empty shard should not invoke cargo nextest run");
      },
      () => JSON.stringify(inventory),
    );
    assert.equal(status3, 0);

    assert.throws(
      () => verify(bundle, baseEnv(root, { MERGE_QUEUE_GROUP: "lib" })),
      /group mismatch/,
    );
    writeFileSync(path.join(bundle, "rust-tests.tar.zst"), "corrupted");
    assert.throws(() => verify(bundle, env), /SHA-256 mismatch/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("main, command helpers, and validation guards enforce explicit bounds and errors", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-guards-"));
  try {
    assert.throws(
      () => verify(root, {}),
      /Set GITHUB_WORKSPACE, GITHUB_SHA and CARGO_TARGET_DIR ending in \/target/,
    );
    assert.throws(
      () => archive(path.join(root, "bogus"), baseEnv(root, { MERGE_QUEUE_GROUP: "bogus" })),
      /Unknown merge-queue group/,
    );
    await assert.rejects(
      () => shard(root, "0", "3", baseEnv(root)),
      /Expected a shard index and total with 1 <= index <= total/,
    );
    assert.throws(
      () => archive(path.join(root, "fail"), baseEnv(root), () => 2),
      /cargo .* exited 2/,
    );

    const seen = [];
    const handlers = {
      archive: (dir) => {
        seen.push(["archive", dir]);
      },
      verify: (dir) => {
        seen.push(["verify", dir]);
        return { empty: true };
      },
      shard: (dir, i, n) => {
        seen.push(["shard", dir, i, n]);
        return 3;
      },
    };
    assert.equal(await main(["archive", "b1"], handlers), 0);
    assert.equal(await main(["verify", "b1"], handlers), 0);
    assert.equal(await main(["shard", "b1", "2", "4"], handlers), 3);
    assert.equal(await main(["unknown"], handlers), 1);
    assert.equal(await main(["archive"], handlers), 1);
    assert.equal(await main(["verify", "b1", "extra"], handlers), 1);
    assert.equal(await main(["shard", "b1", "2"], handlers), 1);
    assert.equal(
      await main(["verify", "b1"], {
        ...handlers,
        verify: () => {
          throw new Error("boom");
        },
      }),
      1,
    );
    assert.deepEqual(seen, [
      ["archive", "b1"],
      ["verify", "b1"],
      ["shard", "b1", "2", "4"],
    ]);

    assert.equal(command(["--version"], process.env), 0);
    assert.match(captureCargo(["--version"], process.env), /^cargo /);
    assert.throws(() => captureCargo(["not-a-cargo-subcommand-xyz"], process.env), /exited/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("listing separates inventory and diagnostics and reports nonzero exit", async () => {
  const env = { PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}` };
  const args = ["nextest", "list"];
  assert.deepEqual(JSON.parse(await listCargo(args, env)), { "rust-suites": {} });
  await assert.rejects(listCargo(args, { ...env, STATUS: "7" }), /exited 7: extracting archive/);
});

test("stalled discovery streams stderr before timing out and reports the process", async () => {
  const env = { PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}` };
  // Linux ps selects the detached session. macOS lacks that selector.
  const active = process.platform === "darwin" ? "unavailable" : ".*no_mistakes --list.*";
  const list = async (stall) => {
    const log = [];
    const write = (chunk) => log.push(chunk);
    const failure = await listCargo(["nextest", "list"], { ...env, STALL: stall }, 1000, {
      write,
    }).catch((error) => error);
    return { message: failure.message, log: log.join("") };
  };
  const [discovery, extraction] = await Promise.all([list("yes"), list("extract")]);
  assert.match(
    discovery.message,
    new RegExp(
      String.raw`timed out after \d+ ms \(test discovery; processes: ${active}; extracted 0 B, never grew; no progress for \d+ ms\), for the second time\nstderr: extracting archive`,
    ),
  );
  assert.match(discovery.log, /Extracted 2 files\ndiscovery stalled/);
  assert.equal(discovery.log.match(/^::warning::cargo nextest list timed out/gm)?.length, 1);
  assert.match(
    extraction.message,
    /timed out after \d+ ms \(archive extraction; processes:.*; extracted 0 B, never grew; no progress for \d+ ms\), for the second time/,
  );
});

test("formatBytes formats extraction sizes across units", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(512), "512 B");
  assert.equal(formatBytes(8192), "8.0 KiB");
  assert.equal(formatBytes(2.5 * 1024 * 1024), "2.5 MiB");
  assert.equal(formatBytes(3.1 * 1024 ** 3), "3.10 GiB");
});

test("a slow listing whose extracted files keep growing passes without warning", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-list-slow-"));
  const extractDir = path.join(root, "extract");
  const log = [];
  try {
    const env = {
      ...process.env,
      PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
      STALL: "slow",
      SLOW_STEPS: "8",
      SLOW_CHUNK_BYTES: "4096",
      SLOW_STEP_SECONDS: "0.3",
    };
    const listed = await listCargo(
      ["nextest", "list", "--extract-to", extractDir],
      env,
      { stallMs: 2000, pollMs: 50 },
      { write: (chunk) => log.push(chunk) },
    );
    assert.deepEqual(JSON.parse(listed), { "rust-suites": {} });
    assert.doesNotMatch(log.join(""), /::warning::/);
    const deps = path.join(extractDir, "target/debug/deps");
    assert.equal(fs.statSync(path.join(deps, "slow_bin_1")).size, 4 * 4096);
    assert.equal(fs.statSync(path.join(deps, "slow_bin_2")).size, 4 * 4096);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a stopped extraction logs extracted size, growth age, processes, and cleans before retry", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-list-stopped-"));
  const extractDir = path.join(root, "extract");
  const log = [];
  try {
    const env = {
      ...process.env,
      PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
      STALL: "extract",
      EXTRACT_BYTES: "8192",
      REQUIRE_CLEAN_EXTRACT: "1",
    };
    const failure = await listCargo(
      ["nextest", "list", "--extract-to", extractDir],
      env,
      { stallMs: 1500, maxMs: 6000, pollMs: 40 },
      { write: (chunk) => log.push(chunk) },
    ).catch((error) => error);
    const active = process.platform === "darwin" ? "unavailable" : "cargo";
    const pattern = new RegExp(
      String.raw`timed out after \d+ ms \(archive extraction; processes: ${active}; extracted 8\.0 KiB, last grew \d+ ms ago; no progress for \d+ ms\)`,
    );
    assert.match(failure.message, pattern);
    assert.match(failure.message, /, for the second time/);
    assert.doesNotMatch(failure.message, /half-written extraction still present/);
    const output = log.join("");
    assert.equal(output.match(/^::warning::cargo nextest list timed out/gm)?.length, 1);
    assert.match(output, pattern);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a retry after a half-written extraction starts from a clean directory and succeeds", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-list-clean-retry-"));
  const starts = path.join(root, "starts");
  const log = [];
  try {
    writeFileSync(path.join(root, "sibling"), "keep");
    const env = {
      ...process.env,
      PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
      STALL: "extract",
      EXTRACT_BYTES: "8192",
      REQUIRE_CLEAN_EXTRACT: "1",
      FAIL_ATTEMPTS: "1",
      NEXTEST_STARTS: starts,
    };
    const listed = await listCargo(
      ["nextest", "list", "--extract-to", root],
      env,
      { stallMs: 1500, maxMs: 6000, pollMs: 40 },
      { write: (chunk) => log.push(chunk) },
    );
    assert.equal(readFileSync(path.join(root, "sibling"), "utf8"), "keep");
    assert.deepEqual(JSON.parse(listed), { "rust-suites": {} });
    assert.equal(readFileSync(starts, "utf8").trim().split("\n").length, 2);
    assert.match(
      log.join(""),
      /^::warning::cargo nextest list timed out .*extracted 8\.0 KiB, last grew \d+ ms ago; no progress for \d+ ms\); starting it once more$/m,
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a progress read error kills the listing group and rejects with the cause", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-list-read-error-"));
  try {
    await assert.rejects(
      listCargo(
        ["nextest", "list", "--extract-to", root],
        {
          ...process.env,
          PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
          STALL: "unreadable",
        },
        { stallMs: 2000, pollMs: 40 },
      ),
      /cargo nextest list progress check failed: ENOTDIR/,
    );
    const pid = Number(readFileSync(path.join(root, "target"), "utf8"));
    assert.throws(() => process.kill(-pid, 0), { code: "ESRCH" });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a listing with never-ending output fails at the hard upper limit", async () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-list-max-"));
  const extractDir = path.join(root, "extract");
  const log = [];
  try {
    const env = {
      ...process.env,
      PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
      STALL: "never-ending",
    };
    const failure = await listCargo(
      ["nextest", "list", "--extract-to", extractDir],
      env,
      { stallMs: 1500, maxMs: 2000, pollMs: 40 },
      { write: (chunk) => log.push(chunk) },
    ).catch((error) => error);
    const active = process.platform === "darwin" ? "unavailable" : String.raw`cargo(?:, sleep)?`;
    const pattern = new RegExp(
      String.raw`timed out after \d+ ms \(archive extraction; processes: ${active}; extracted 0 B, never grew; reached 2000 ms limit\)`,
    );
    assert.match(failure.message, pattern);
    assert.match(failure.message, /, for the second time/);
    const output = log.join("");
    assert.equal(output.match(/^::warning::cargo nextest list timed out/gm)?.length, 1);
    assert.match(output, pattern);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a listing that hangs is stopped with its children and started once more", async () => {
  const stalled = stalledStarts(1);
  const log = [];
  try {
    const env = { ...process.env, ...stalled.env };
    const listed = await listCargo(["nextest", "list"], env, 2000, {
      write: (chunk) => log.push(chunk),
    });
    assert.deepEqual(JSON.parse(listed), { "rust-suites": {} });
    assert.equal(stalled.count(), 2);
    assert.match(
      log.join(""),
      /^::warning::cargo nextest list timed out .*; starting it once more$/m,
    );
    const [listing] = stalled.listings();
    await waitFor(() => !isRunning(listing), "the hung listing process is gone");
  } finally {
    stalled.remove();
  }
});

test("listing timeout identifies active binaries without dumping arbitrary arguments", () => {
  const { extracting, snapshot } = JSON.parse(
    readFileSync(path.join(import.meta.dirname, "fixtures/nextest-list/status.json"), "utf8"),
  );
  assert.equal(
    listingStatus(extracting, snapshot),
    "test discovery; processes: cargo-nextest, suite_a --list, suite_b --list",
  );
  assert.equal(
    listingStatus(extracting, "bash /tools/cargo nextest list\n[sleep]\n[sleep] <defunct>"),
    "archive extraction; processes: cargo",
  );
  assert.equal(listingStatus(extracting, null), "archive extraction; processes: unavailable");
  assert.equal(listingStatus("", ""), "startup; processes: unavailable");
});

test("run watchdog reports nested workers once and preserves streams and status", () => {
  const signal = createWatchdogSignal();
  const fixtureRoot = path.join(import.meta.dirname, "fixtures");
  const stalled = [path.join(fixtureRoot, "nextest-run")];
  const quick = [path.join(fixtureRoot, "nextest-run-quick"), ...stalled];
  const cases = [
    {
      limits: { delayMs: 50 },
      fixtureDirectories: stalled,
      backtraces: 3,
      diagnostics: true,
      usesSignal: true,
    },
    {
      limits: {},
      fixtureDirectories: quick,
      backtraces: 0,
      diagnostics: false,
      usesSignal: false,
    },
  ];
  try {
    for (const { limits, fixtureDirectories, backtraces, diagnostics, usesSignal } of cases) {
      const result = runNextestFixture(limits, {
        PATH: [...fixtureDirectories, process.env.PATH].join(path.delimiter),
        NEXTEST_SAMPLE_FIFO: usesSignal ? signal.fifo : "",
      });
      if (usesSignal) assertWatchdogCompleted(result);
      assert.equal(result.status, 7, result.stderr);
      assert.match(result.stderr, /sample stderr/);
      assert.match(result.stdout, /sample stdout/);
      assert.doesNotMatch(result.stdout, /unrelated/);
      assert.equal(result.stdout.match(/sample backtrace/g)?.length ?? 0, backtraces);
      assert.equal(result.stderr.includes("collecting process tree"), diagnostics);
    }
  } finally {
    closeWatchdogSignal(signal);
  }
});

test("failed diagnostics preserve the test failure", () => {
  const signal = createWatchdogSignal();
  try {
    const result = runNextestFixture(
      { delayMs: 50 },
      {
        PATH: `${import.meta.dirname}/fixtures/nextest-run:${process.env.PATH}`,
        SAMPLE_TREE_MISSING: "yes",
        NEXTEST_SAMPLE_FIFO: signal.fifo,
      },
    );
    assertWatchdogCompleted(result);
    assert.equal(result.status, 7, result.stderr);
    assert.match(result.stderr, /nextest process tree unavailable/);
    assert.match(result.stderr, /Incomplete nextest diagnostics/);
  } finally {
    closeWatchdogSignal(signal);
  }
});

test("a run that hangs before its first test is stopped with its children and started once more", async () => {
  const stalled = stalledStarts(1);
  try {
    const result = runNextestFixture({ startMs: 2000 }, stalled.env);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(stalled.count(), 2);
    assert.match(result.stderr, /started no test within 2000 ms/);
    assert.match(
      result.stderr,
      /^::warning::Stopped cargo nextest run .* starting it once more\n[^]*Starting 1 test/m,
    );
    const [listing] = stalled.listings();
    await waitFor(() => !isRunning(listing), "the hung listing process is gone");
    // The diagnosis reads the real /proc, which only Linux has.
    if (process.platform === "linux")
      assert.match(result.stdout, /Threads of PID \d+: .*no_mistakes --list --format terse/);
    // The system call and the stack need root there.
    if (process.platform === "linux" && spawnSync("sudo", ["-n", "true"]).status === 0) {
      assert.match(result.stdout, new RegExp(`/proc/${listing}/task/\\d+/wchan:\\w*pipe_write`));
      assert.match(result.stdout, new RegExp(`/proc/${listing}/task/\\d+/syscall:\\d+ 0x1 `));
      assert.match(result.stdout, new RegExp(`/proc/${listing}/task/\\d+/stack:.*pipe_write`));
      assert.doesNotMatch(result.stderr, /unavailable|Incomplete/);
    }
  } finally {
    stalled.remove();
  }
});

test("a second hang before the first test fails the shard", () => {
  const stalled = stalledStarts(2);
  try {
    const result = runNextestFixture({ startMs: 1000 }, stalled.env);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(stalled.count(), 2);
    assert.match(result.stderr, /hung twice before its first test/);
  } finally {
    stalled.remove();
  }
});

test("a run that hangs after its first test started is diagnosed and never repeated", () => {
  const signal = createWatchdogSignal();
  const starts = path.join(signal.directory, "starts");
  try {
    const result = runNextestFixture(
      { startMs: 2000, delayMs: 2500 },
      {
        PATH: `${import.meta.dirname}/fixtures/nextest-run:${process.env.PATH}`,
        NEXTEST_SAMPLE_FIFO: signal.fifo,
        NEXTEST_STARTS: starts,
      },
    );
    assertWatchdogCompleted(result);
    assert.equal(result.status, 7, result.stderr);
    assert.equal(readFileSync(starts, "utf8"), "start\n");
    assert.match(result.stderr, /still active; collecting process tree/);
    assert.doesNotMatch(result.stderr, /started no test/);
  } finally {
    closeWatchdogSignal(signal);
  }
});

test("a cancelled step stops nextest and its children", async () => {
  const stalled = stalledStarts(1);
  const runner = spawn(process.execPath, nextestFixtureArgs({}), {
    cwd: import.meta.dirname,
    env: { ...process.env, ...stalled.env },
    stdio: "ignore",
  });
  const exited = once(runner, "exit");
  try {
    await waitFor(() => stalled.listings().length === 1, "the listing process runs");
    runner.kill("SIGTERM");
    assert.deepEqual(await exited, [null, "SIGTERM"]);
    const [listing] = stalled.listings();
    await waitFor(() => !isRunning(listing), "the listing process is gone");
  } finally {
    runner.kill("SIGKILL");
    stalled.remove();
  }
});

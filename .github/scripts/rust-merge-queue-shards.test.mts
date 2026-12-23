import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import fs, { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test as nodeTest } from "node:test";
const test = globalThis.test ?? nodeTest;
import {
  archive,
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

function runNextestFixture(delay, overrides) {
  return spawnSync(
    process.execPath,
    [
      "--input-type=module",
      "-e",
      `import { runNextest } from "./rust-merge-queue-shards.mts";
       process.exitCode = await runNextest(["nextest", "run"], process.env, ${delay});`,
    ],
    {
      cwd: import.meta.dirname,
      encoding: "utf8",
      timeout: 5000,
      env: { ...process.env, ...overrides },
    },
  );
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
    const strip = [];
    const record = (args, env) => {
      calls.push(args);
      strip.push(env.CARGO_PROFILE_TEST_STRIP);
      return 0;
    };
    archive(
      warmDir,
      baseEnv(root, { MERGE_QUEUE_GROUP: "all", MERGE_QUEUE_WARM_ONLY: "true" }),
      record,
    );
    assert.equal(calls.length, 2);
    // The warm build seeds the cache that the archive build restores, so both must strip alike.
    archive(path.join(root, "built"), baseEnv(root, { MERGE_QUEUE_GROUP: "lib" }), (args, env) => {
      writeFileSync(args[args.indexOf("--archive-file") + 1], "archive");
      return record(args, env);
    });
    assert.deepEqual(strip, ["symbols", "symbols", "symbols"]);
    calls.length = 2;
    assert.ok(calls[0].includes("--lib"));
    assert.ok(calls[0].includes("--no-run"));
    assert.ok(calls[0].includes("profile.test.package.no-mistakes.codegen-units=64"));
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

    const filteredInventory = {
      "rust-suites": {
        "no-mistakes": {
          testcases: {
            "only::match": { ignored: false, "filter-match": { status: "matches" } },
            "other::mismatch": {
              ignored: false,
              "filter-match": { status: "mismatch", reason: "expression" },
            },
          },
        },
      },
    };
    const filteredBundle = path.join(root, "filtered-bundle");
    const filteredEnv = baseEnv(root, {
      MERGE_QUEUE_GROUP: "lib",
      CARGO_TEST_PLAN_FILTER:
        "!package(=no-mistakes) | (binary_id(=no-mistakes) & (test(/^only::/)))",
    });
    archive(filteredBundle, filteredEnv, (args) => {
      writeFileSync(args[args.indexOf("--archive-file") + 1], "fake-zst");
      return 0;
    });
    const listCalls = [];
    const filteredRunCalls = [];
    const matchedStatus = await shard(
      filteredBundle,
      "1",
      "3",
      filteredEnv,
      (args) => {
        filteredRunCalls.push(args);
        return 0;
      },
      (listArgs) => {
        listCalls.push(listArgs);
        return JSON.stringify(filteredInventory);
      },
    );
    assert.equal(matchedStatus, 0);
    const fIdx = listCalls[0].indexOf("--filterset");
    assert.notEqual(fIdx, -1);
    assert.equal(listCalls[0][fIdx + 1], filteredEnv.CARGO_TEST_PLAN_FILTER);
    assert.equal(filteredRunCalls.length, 1);
    assert.ok(filteredRunCalls[0].includes("binary_id(=no-mistakes) & test(/^(?:only::match)$/)"));

    const excessFilteredStatus = await shard(
      filteredBundle,
      "2",
      "3",
      filteredEnv,
      () => {
        throw new Error("excess filtered shard should not invoke cargo nextest run");
      },
      () => JSON.stringify(filteredInventory),
    );
    assert.equal(excessFilteredStatus, 0);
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
  const env = {
    PATH: `${import.meta.dirname}/fixtures/nextest-list:${process.env.PATH}`,
    STALL: "yes",
  };
  const diagnostics = [];
  const log = { write: (chunk) => diagnostics.push(chunk) };
  // Linux ps selects the detached session. macOS lacks that selector.
  const active = process.platform === "darwin" ? "unavailable" : ".*no_mistakes --list.*";
  await assert.rejects(
    listCargo(["nextest", "list"], env, 1000, log),
    new RegExp(
      String.raw`timed out after \d+ ms \(test discovery; processes: ${active}\)\nstderr: extracting archive`,
    ),
  );
  assert.match(diagnostics.join(""), /Extracted 2 files\ndiscovery stalled/);
  await assert.rejects(
    listCargo(["nextest", "list"], { ...env, STALL: "extract" }, 1000, log),
    /timed out after \d+ ms \(archive extraction; processes:/,
  );
});

test("listing timeout identifies active binaries without dumping arbitrary arguments", () => {
  const { extracting, snapshot } = JSON.parse(
    readFileSync(path.join(import.meta.dirname, "fixtures/nextest-list/status.json"), "utf8"),
  );
  assert.equal(
    listingStatus(extracting, snapshot),
    "test discovery; processes: cargo-nextest, suite_a --list, suite_b --list",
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
    { delay: 50, fixtureDirectories: stalled, backtraces: 3, diagnostics: true, usesSignal: true },
    {
      delay: 60_000,
      fixtureDirectories: quick,
      backtraces: 0,
      diagnostics: false,
      usesSignal: false,
    },
  ];
  try {
    for (const { delay, fixtureDirectories, backtraces, diagnostics, usesSignal } of cases) {
      const result = runNextestFixture(delay, {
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
    const result = runNextestFixture(50, {
      PATH: `${import.meta.dirname}/fixtures/nextest-run:${process.env.PATH}`,
      SAMPLE_TREE_MISSING: "yes",
      NEXTEST_SAMPLE_FIFO: signal.fifo,
    });
    assertWatchdogCompleted(result);
    assert.equal(result.status, 7, result.stderr);
    assert.match(result.stderr, /nextest process tree unavailable/);
    assert.match(result.stderr, /Incomplete nextest diagnostics/);
  } finally {
    closeWatchdogSignal(signal);
  }
});

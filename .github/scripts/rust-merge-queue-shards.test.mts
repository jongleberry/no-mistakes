import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import {
  archive,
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

test("archive writes verified bundle metadata and supports warm-only and empty selections", () => {
  const root = mkdtempSync(path.join(tmpdir(), "mq-shards-"));
  try {
    const warmDir = path.join(root, "warm");
    const calls = [];
    archive(
      warmDir,
      baseEnv(root, { MERGE_QUEUE_GROUP: "all", MERGE_QUEUE_WARM_ONLY: "true" }),
      (args) => {
        calls.push(args);
        return 0;
      },
    );
    assert.equal(calls.length, 2);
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
    assert.equal(shard(emptyDir, "1", "4", baseEnv(root, { MERGE_QUEUE_GROUP: "integration" })), 0);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("archive, verify, weightedPartition, and shard run weighted filtersets and guard mismatches", () => {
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
    const status1 = shard(
      bundle,
      "1",
      "4",
      env,
      (args, runEnv) => {
        shardRuns.push({ args, runner: runEnv.CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER });
        return 0;
      },
      (listArgs) => {
        assert.equal(existsSync(path.dirname(env.CARGO_TARGET_DIR)), true);
        assert.ok(listArgs.includes("--extract-overwrite"));
        return JSON.stringify(inventory);
      },
    );
    assert.equal(status1, 0);
    assert.equal(shardRuns.length, 1);
    assert.ok(shardRuns[0].args.includes("--filterset"));
    assert.match(shardRuns[0].runner, /libtest-argv-runner\.sh$/);

    const status3 = shard(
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

test("main, command helpers, and validation guards enforce explicit bounds and errors", () => {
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
    assert.throws(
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
    assert.equal(main(["archive", "b1"], handlers), 0);
    assert.equal(main(["verify", "b1"], handlers), 0);
    assert.equal(main(["shard", "b1", "2", "4"], handlers), 3);
    assert.equal(main(["unknown"], handlers), 1);
    assert.equal(main(["archive"], handlers), 1);
    assert.equal(main(["verify", "b1", "extra"], handlers), 1);
    assert.equal(main(["shard", "b1", "2"], handlers), 1);
    assert.equal(
      main(["verify", "b1"], {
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
      CARGO_TEST_PLAN_FILTER: "!package(=no-mistakes) | (binary_id(=no-mistakes) & (test(/^only::/)))",
    });
    archive(filteredBundle, filteredEnv, (args) => {
      writeFileSync(args[args.indexOf("--archive-file") + 1], "fake-zst");
      return 0;
    });
    const listCalls = [];
    const filteredRunCalls = [];
    const matchedStatus = shard(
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

    const excessFilteredStatus = shard(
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

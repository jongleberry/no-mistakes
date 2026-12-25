import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { collectCargoUnits } from "./native-cargo-units.mts";
import {
  collectActiveArtifacts,
  collectBuildScripts,
  formatUsageReport,
  inspectDebugUsage,
  packageNameFromId,
  pruneDebugCache,
  runCli,
} from "./native-cache-prune.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = path.resolve(import.meta.dirname, "../..");
const fixturesRoot = path.join(root, "fixtures/ci-native-cache");

function requireCargo1100OrNewer() {
  const probe = spawnSync("cargo", ["--version"], { encoding: "utf8" });
  assert.equal(
    probe.status,
    0,
    `Real-Cargo native cache reuse test requires cargo >= 1.100.0 (spawn failed: ${probe.error?.message || probe.stderr})`,
  );
  const match = probe.stdout.match(/^cargo\s+(\d+)\.(\d+)\.(\d+)/);
  assert.ok(match, `Unable to parse cargo --version output: ${probe.stdout}`);
  const major = Number(match[1]);
  const minor = Number(match[2]);
  assert.ok(
    major > 1 || (major === 1 && minor >= 100),
    `Real-Cargo native cache reuse test requires cargo >= 1.100.0, found ${probe.stdout.trim()}`,
  );
}

test("both native jobs prune stale target/debug artifacts only before main cache saves and cannot fail the build", () => {
  const { jobs } = readWorkflow(path.join(root, ".github/workflows/ci.yml"));
  for (const jobName of ["native-api-tests", "native-api-tests-macos"]) {
    const steps = jobs[jobName].steps;
    const build = steps.find((step) => step.name === "Build native CLI and N-API addon");
    const save = steps.find((step) => step.name === "Save verified workspace artifacts");
    assert.ok(build && save, jobName);
    assert.ok(steps.indexOf(build) < steps.indexOf(save), jobName);
    assert.match(
      build.run,
      /if \[\[ "\$COLD_BUILD" != true && "\$GITHUB_REF" == refs\/heads\/main && "\$NATIVE_RUST_CACHE_HIT" != true \]\]; then\s+node \.github\/scripts\/native-cache-prune\.mts prune target target\/native-build-diagnostics \|\| echo "::warning::Native cache prune failed; keeping full target\/debug"\s+node \.github\/scripts\/cargo-cache-inputs\.mts capture/,
      jobName,
    );
  }
});

test("collectBuildScripts and packageNameFromId normalize Cargo JSON metadata", () => {
  assert.throws(() => collectBuildScripts("", { root: "" }), /requires root/);
  const output = [
    "not json",
    '{"reason":"build-script-executed", malformed',
    JSON.stringify({ reason: "compiler-artifact", package_id: "demo 0.1.0" }),
    JSON.stringify({
      reason: "build-script-executed",
      out_dir: "/repo/target/debug/build/libz-sys/3e3f38c6b1430328/out",
    }),
    JSON.stringify({
      reason: "build-script-executed",
      out_dir: "/repo/target/debug/build/libz-sys/3e3f38c6b1430328/out",
    }),
    JSON.stringify({
      reason: "build-script-executed",
      out_dir: "/external/out",
    }),
  ].join("\n");
  assert.deepEqual(collectBuildScripts(output, { root: "/repo", targetDirectory: "target" }), {
    schemaVersion: 1,
    outDirs: ["../external/out", "target/debug/build/libz-sys/3e3f38c6b1430328/out"],
  });

  assert.deepEqual(
    collectBuildScripts(
      JSON.stringify({
        reason: "build-script-executed",
        out_dir: "D:\\a\\repo\\target\\debug\\build\\stacker\\1c66d707bbae5a7f\\out",
      }),
      { root: "D:\\a\\repo", targetDirectory: "target" },
    ),
    {
      schemaVersion: 1,
      outDirs: ["target/debug/build/stacker/1c66d707bbae5a7f/out"],
    },
  );

  assert.equal(packageNameFromId("path+file:///repo/crates/no-mistakes#0.109.132"), "no-mistakes");
  assert.equal(
    packageNameFromId("registry+https://github.com/rust-lang/crates.io-index#serde@1.0.229"),
    "serde",
  );
  assert.equal(packageNameFromId("no-mistakes 0.109.132 (path+file:///repo)"), "no-mistakes");
  assert.equal(packageNameFromId(""), null);
  assert.equal(packageNameFromId(null), null);
});

test("pruneDebugCache removes stale new-layout hashes, legacy leftovers, and keeps active units", () => {
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-new-"));
  const targetDir = path.join(scratch, "target");
  const debugDir = path.join(targetDir, "debug");
  const diagnosticsDir = path.join(targetDir, "native-build-diagnostics");
  try {
    fs.cpSync(path.join(fixturesRoot, "new-layout"), scratch, { recursive: true });

    const dryLogs = [];
    const dry = runCli(["dry-run", targetDir, diagnosticsDir], { log: (line) => dryLogs.push(line) });
    assert.equal(dry.skipped, false);
    assert.ok(dry.stalePaths.length >= 6);
    assert.equal(
      fs.existsSync(path.join(debugDir, "build/serde/2222222222222222")),
      true,
      "dry-run must not delete files",
    );
    assert.match(dryLogs.join("\n"), /largest target\/debug\/build packages:/);
    assert.match(dryLogs.join("\n"), /largest files in target\/debug\/deps:/);

    const pruneLogs = [];
    const pruned = runCli(["prune", targetDir, diagnosticsDir], {
      log: (line) => pruneLogs.push(line),
    });
    assert.equal(pruned.skipped, false);
    assert.ok(pruned.after.totalBytes < pruned.before.totalBytes);
    assert.equal(fs.existsSync(path.join(debugDir, "build/serde/1111111111111111")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "build/serde/2222222222222222")), false);
    assert.equal(fs.existsSync(path.join(debugDir, "build/old-crate")), false);
    assert.equal(fs.existsSync(path.join(debugDir, "build/libz-sys/4444444444444444")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "build/no-mistakes/5555555555555555")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "build/no-mistakes/6666666666666666")), false);
    assert.equal(fs.existsSync(path.join(debugDir, "build/unmatched/7777777777777777")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "build/log-crate/8888888888888888")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "deps/libstale-aaaaaaaaaaaaaaaa.rlib")), false);
    assert.equal(fs.existsSync(path.join(debugDir, ".fingerprint/stale-aaaaaaaaaaaaaaaa")), false);
    assert.equal(fs.existsSync(path.join(debugDir, "build/legacy-bbbbbbbbbbbbbbbb")), false);
    assert.equal(fs.existsSync(path.join(debugDir, "incremental/session")), false);
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true });
  }
});

test("pruneDebugCache supports legacy Cargo deps/fingerprint layout and skips safely on incomplete inputs", () => {
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-legacy-"));
  const targetDir = path.join(scratch, "target");
  const debugDir = path.join(targetDir, "debug");
  const diagnosticsDir = path.join(targetDir, "native-build-diagnostics");
  try {
    fs.cpSync(path.join(fixturesRoot, "legacy-layout"), scratch, { recursive: true });

    const pruned = pruneDebugCache({ targetDir, diagnosticsDir, dryRun: false, log: () => {} });
    assert.equal(pruned.skipped, false);
    assert.equal(fs.existsSync(path.join(debugDir, "deps/libkeep-1111111111111111.rlib")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "deps/libdrop-2222222222222222.rlib")), false);
    assert.equal(fs.existsSync(path.join(debugDir, ".fingerprint/keep-1111111111111111")), true);
    assert.equal(fs.existsSync(path.join(debugDir, ".fingerprint/drop-2222222222222222")), false);
    assert.equal(fs.existsSync(path.join(debugDir, "build/script-3333333333333333")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "build/script-4444444444444444")), true);
    assert.equal(fs.existsSync(path.join(debugDir, "build/script-5555555555555555")), false);

    assert.throws(
      () => collectActiveArtifacts({ debugDir, cargoUnits: { units: [] } }),
      /Refusing to prune/,
    );
    assert.throws(() => runCli(["invalid"]), /Usage:/);
    const missing = inspectDebugUsage(path.join(scratch, "does-not-exist"));
    assert.equal(missing.totalBytes, 0);
    assert.match(formatUsageReport("empty", missing), /0\.0 MiB/);
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true });
  }
});

test("pruneDebugCache skips pruning without deleting files when diagnostics are incomplete or unreadable", () => {
  const incompleteFixtures = path.join(fixturesRoot, "incomplete-diagnostics");
  const scenarios = [
    {
      name: "missing target/debug",
      prepare: (scratch) => fs.rmSync(path.join(scratch, "target/debug"), { recursive: true, force: true }),
      expectedReason: /target\/debug does not exist/,
    },
    {
      name: "missing cargo-units.json",
      prepare: (scratch) => fs.rmSync(path.join(scratch, "target/native-build-diagnostics/cargo-units.json")),
      expectedReason: /missing cargo-units\.json/,
    },
    {
      name: "empty cargo-units.json",
      prepare: (scratch) =>
        fs.cpSync(
          path.join(incompleteFixtures, "empty-units.json"),
          path.join(scratch, "target/native-build-diagnostics/cargo-units.json"),
        ),
      expectedReason: /recorded no compiler-artifact units/,
    },
    {
      name: "malformed cargo-units.json",
      prepare: (scratch) =>
        fs.cpSync(
          path.join(incompleteFixtures, "malformed.json"),
          path.join(scratch, "target/native-build-diagnostics/cargo-units.json"),
        ),
      expectedReason: /unreadable cargo-units\.json/,
    },
    {
      name: "missing build-scripts.json",
      prepare: (scratch) => fs.rmSync(path.join(scratch, "target/native-build-diagnostics/build-scripts.json")),
      expectedReason: /missing build-scripts\.json/,
    },
    {
      name: "build-scripts.json missing outDirs",
      prepare: (scratch) =>
        fs.cpSync(
          path.join(incompleteFixtures, "empty-units.json"),
          path.join(scratch, "target/native-build-diagnostics/build-scripts.json"),
        ),
      expectedReason: /missing outDirs/,
    },
  ];

  for (const scenario of scenarios) {
    const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-skip-"));
    try {
      fs.cpSync(path.join(fixturesRoot, "new-layout"), scratch, { recursive: true });
      scenario.prepare(scratch);
      const logs = [];
      const result = pruneDebugCache({
        targetDir: path.join(scratch, "target"),
        diagnosticsDir: path.join(scratch, "target/native-build-diagnostics"),
        dryRun: false,
        log: (line) => logs.push(line),
      });
      assert.equal(result.skipped, true, scenario.name);
      assert.match(result.reason, scenario.expectedReason, scenario.name);
      assert.equal(result.stalePaths.length, 0, scenario.name);
      assert.match(logs.join("\n"), /::warning::Skipping native cache prune/, scenario.name);
      if (scenario.name !== "missing target/debug") {
        assert.equal(
          fs.existsSync(path.join(scratch, "target/debug/build/serde/2222222222222222")),
          true,
          `${scenario.name}: must keep full target/debug untouched`,
        );
      }
    } finally {
      fs.rmSync(scratch, { recursive: true, force: true });
    }
  }
});

test("pruning a real multi-crate Cargo build removes stale hashes while preserving 100% fresh reuse", () => {
  requireCargo1100OrNewer();
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-cargo-"));
  try {
    fs.cpSync(path.join(fixturesRoot, "cargo-workspace"), scratch, { recursive: true });

    const env = { ...process.env, CARGO_INCREMENTAL: "0" };
    const diagnosticsDir = path.join(scratch, "target/native-build-diagnostics");
    const build = () => {
      const res = spawnSync(
        "cargo",
        ["build", "-p", "core-pkg", "-p", "napi-pkg", "--verbose", "--message-format=json-render-diagnostics"],
        { cwd: scratch, env, encoding: "utf8" },
      );
      assert.equal(res.status, 0, res.stderr);
      fs.mkdirSync(diagnosticsDir, { recursive: true });
      const units = collectCargoUnits(res.stdout, { root: scratch, targetDirectory: "target" });
      fs.writeFileSync(path.join(diagnosticsDir, "cargo-units.json"), JSON.stringify(units));
      fs.writeFileSync(
        path.join(diagnosticsDir, "build-scripts.json"),
        JSON.stringify(collectBuildScripts(res.stdout, { root: scratch, targetDirectory: "target" })),
      );
      fs.writeFileSync(path.join(diagnosticsDir, "cargo.log"), res.stderr);
      return units;
    };

    // Build v0.1.0, then bump dep to v0.2.0 and rebuild so stale v0.1.0 hashes accumulate.
    build();
    fs.cpSync(path.join(scratch, "dep-v2.toml"), path.join(scratch, "dep/Cargo.toml"));
    build();

    const buildDir = path.join(scratch, "target/debug/build");
    const depHashesBefore = fs.readdirSync(path.join(buildDir, "dep"));
    assert.equal(depHashesBefore.length, 2, "expected stale + active dep hashes before prune");

    const firstPrune = pruneDebugCache({
      targetDir: path.join(scratch, "target"),
      diagnosticsDir,
      dryRun: false,
      log: () => {},
    });
    assert.equal(firstPrune.skipped, false);
    assert.ok(firstPrune.stalePaths.length >= 3, "expected stale dep/core/napi hashes to be pruned");
    assert.equal(fs.readdirSync(path.join(buildDir, "dep")).length, 1);

    // Rebuilding right after prune must report 100% fresh units (0 compiled).
    const afterFirst = build();
    assert.equal(afterFirst.counts.compiled, 0, JSON.stringify(afterFirst.units));
    assert.ok(afterFirst.counts.fresh >= 4);

    // Pruning again after an all-fresh build (no --out-dir lines in cargo.log) must keep all units fresh.
    const secondPrune = pruneDebugCache({
      targetDir: path.join(scratch, "target"),
      diagnosticsDir,
      dryRun: false,
      log: () => {},
    });
    assert.equal(secondPrune.skipped, false);
    assert.equal(secondPrune.stalePaths.length, 0);
    const afterSecond = build();
    assert.equal(afterSecond.counts.compiled, 0, JSON.stringify(afterSecond.units));
    assert.equal(afterSecond.counts.fresh, afterFirst.counts.fresh);
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true });
  }
});

test("the Linux and merge-queue jobs prune from their own Cargo messages before saving on main", () => {
  const { jobs } = readWorkflow(path.join(root, ".github/workflows/ci.yml"));
  for (const [jobName, buildName, pruneName, target, messages] of [
    [
      "linux-runtime",
      "Build Linux CLI and N-API addon",
      "Prune stale Linux build units",
      "target",
      '"$RUNNER_TEMP/linux-cargo-messages.jsonl"',
    ],
    [
      "rust-tests-merge-group-build",
      "Build and archive merge-queue Rust tests",
      "Prune stale merge-queue build units",
      '"$CARGO_TARGET_DIR"',
      "target/merge-queue-bundle/cargo-messages.jsonl",
    ],
  ]) {
    const { steps } = jobs[jobName];
    const index = (name) => steps.findIndex((step) => step.name === name);
    const prune = steps[index(pruneName)];
    const capture = steps.findIndex((step) => step.run?.includes("cargo-cache-inputs.mts capture"));
    assert.ok(index(buildName) < index(pruneName) && index(pruneName) < capture, jobName);
    assert.ok(capture < index("Save verified workspace artifacts"), jobName);
    assert.equal(
      prune.run,
      `node .github/scripts/native-cache-prune.mts prune-messages ${target} ${messages}`,
    );
    assert.equal(prune.if, steps[capture].if, jobName);
    assert.equal(prune["continue-on-error"], true, jobName);
  }
});

test("prune-messages keeps the units of every invocation that shares the message file", () => {
  requireCargo1100OrNewer();
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-messages-"));
  const script = path.join(import.meta.dirname, "native-cache-prune.mts");
  const messages = path.join(scratch, "messages.jsonl");
  const prune = () => {
    const result = spawnSync(process.execPath, [script, "prune-messages", "target", messages], {
      cwd: scratch,
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout;
  };
  const build = () => {
    const outputs = ["core-pkg", "napi-pkg"].map((name) => {
      const result = spawnSync(
        "cargo",
        ["test", "--no-run", "-p", name, "--message-format=json-render-diagnostics"],
        { cwd: scratch, env: { ...process.env, CARGO_INCREMENTAL: "0" }, encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return result.stdout;
    });
    fs.writeFileSync(messages, outputs.join(""));
    return collectCargoUnits(outputs.join(""), { root: scratch }).counts;
  };
  try {
    fs.cpSync(path.join(fixturesRoot, "cargo-workspace"), scratch, { recursive: true });
    build();
    fs.cpSync(path.join(scratch, "dep-v2.toml"), path.join(scratch, "dep/Cargo.toml"));
    build();
    const hashes = () => fs.readdirSync(path.join(scratch, "target/debug/build/dep"));
    assert.equal(hashes().length, 2);

    const saved = fs.readFileSync(messages);
    fs.rmSync(messages);
    assert.match(prune(), /::warning::Skipping native cache prune \(missing Cargo messages\)/);
    assert.equal(hashes().length, 2);

    fs.writeFileSync(messages, saved);
    assert.match(prune(), /\[native-cache\] pruned:/);
    assert.equal(hashes().length, 1);
    assert.equal(build().compiled, 0);
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true });
  }
});

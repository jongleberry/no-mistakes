const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { collectCargoUnits } = require("./native-cargo-units.cjs");
const {
  collectActiveArtifacts,
  collectBuildScripts,
  formatUsageReport,
  inspectDebugUsage,
  packageNameFromId,
  pruneDebugCache,
  runCli,
} = require("./native-cache-prune.cjs");
const { readWorkflow } = require("./workflow-contract.cjs");

const root = path.resolve(__dirname, "../..");
const hasCargo = spawnSync("cargo", ["--version"], { encoding: "utf8" }).status === 0;

test("both native jobs prune stale target/debug artifacts only before main cache saves", () => {
  const { jobs } = readWorkflow(path.join(root, ".github/workflows/ci.yml"));
  for (const jobName of ["native-api-tests", "native-api-tests-macos"]) {
    const steps = jobs[jobName].steps;
    const build = steps.find((step) => step.name === "Build native CLI and N-API addon");
    const save = steps.find((step) => step.name === "Save verified workspace artifacts");
    assert.ok(build && save, jobName);
    assert.ok(steps.indexOf(build) < steps.indexOf(save), jobName);
    assert.match(
      build.run,
      /if \[\[ "\$COLD_BUILD" != true && "\$GITHUB_REF" == refs\/heads\/main && "\$NATIVE_RUST_CACHE_HIT" != true \]\]; then\s+node \.github\/scripts\/native-cache-prune\.cjs prune target target\/native-build-diagnostics\s+node \.github\/scripts\/cargo-cache-inputs\.cjs capture/,
      jobName,
    );
  }
});

function writeFixtureFile(filePath, content = "x") {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, content);
}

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
    // Active dependency unit + stale old hash of same dependency
    writeFixtureFile(
      path.join(debugDir, "build/serde/1111111111111111/out/libserde-1111111111111111.rlib"),
      "active-serde",
    );
    writeFixtureFile(
      path.join(debugDir, "build/serde/2222222222222222/out/libserde-2222222222222222.rlib"),
      "stale-serde-payload-bytes",
    );
    // Completely stale crate (all hash dirs stale -> whole package dir removed)
    writeFixtureFile(
      path.join(debugDir, "build/old-crate/3333333333333333/out/libold.rlib"),
      "stale-old-crate",
    );
    // Active build-script-executed out_dir
    writeFixtureFile(
      path.join(debugDir, "build/libz-sys/4444444444444444/out/libz.a"),
      "active-build-script",
    );
    // Uplifted binary matched by content (separate copy, not hardlinked)
    writeFixtureFile(path.join(debugDir, "no-mistakes"), "binary-bytes-v2");
    writeFixtureFile(
      path.join(debugDir, "build/no-mistakes/5555555555555555/out/no-mistakes"),
      "binary-bytes-v2",
    );
    writeFixtureFile(
      path.join(debugDir, "build/no-mistakes/6666666666666666/out/no-mistakes"),
      "binary-bytes-v1-stale",
    );
    // Uplifted cdylib whose hash cannot be matched -> fail-closed keeps package hashes
    writeFixtureFile(path.join(debugDir, "libunmatched.so"), "unmatched-bytes");
    writeFixtureFile(
      path.join(debugDir, "build/unmatched/7777777777777777/out/other.so"),
      "different-size-bytes",
    );
    // Unit discovered via cargo.log --out-dir
    writeFixtureFile(
      path.join(debugDir, "build/log-crate/8888888888888888/out/liblog.rlib"),
      "from-log",
    );
    // Legacy leftovers under deps/, .fingerprint/, legacy build/, and incremental/
    writeFixtureFile(path.join(debugDir, "deps/libstale-aaaaaaaaaaaaaaaa.rlib"), "legacy-dep");
    writeFixtureFile(
      path.join(debugDir, ".fingerprint/stale-aaaaaaaaaaaaaaaa/lib-stale"),
      "legacy-fp",
    );
    writeFixtureFile(
      path.join(debugDir, "build/legacy-bbbbbbbbbbbbbbbb/build-script-build"),
      "legacy-build",
    );
    writeFixtureFile(path.join(debugDir, "incremental/session/work.o"), "inc");

    writeFixtureFile(
      path.join(diagnosticsDir, "cargo-units.json"),
      JSON.stringify({
        units: [
          {
            package_id: "registry+x#serde@1.0.0",
            filenames: ["target/debug/build/serde/1111111111111111/out/libserde-1111111111111111.rlib"],
          },
          {
            package_id: "path+file:///repo/crates/no-mistakes#0.1.0",
            filenames: ["target/debug/no-mistakes"],
          },
          {
            package_id: "path+file:///repo/crates/unmatched#0.1.0",
            filenames: ["target/debug/libunmatched.so"],
          },
        ],
      }),
    );
    writeFixtureFile(
      path.join(diagnosticsDir, "build-scripts.json"),
      JSON.stringify({
        schemaVersion: 1,
        outDirs: ["target/debug/build/libz-sys/4444444444444444/out"],
      }),
    );
    writeFixtureFile(
      path.join(diagnosticsDir, "cargo.log"),
      "Running `rustc --out-dir /repo/target/debug/build/log-crate/8888888888888888/out`\n",
    );

    const dryLogs = [];
    const dry = runCli(["dry-run", targetDir, diagnosticsDir], { log: (line) => dryLogs.push(line) });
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

test("pruneDebugCache supports legacy Cargo deps/fingerprint layout and fails closed on empty units", () => {
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-legacy-"));
  const targetDir = path.join(scratch, "target");
  const debugDir = path.join(targetDir, "debug");
  const diagnosticsDir = path.join(targetDir, "native-build-diagnostics");
  try {
    writeFixtureFile(path.join(debugDir, "deps/libkeep-1111111111111111.rlib"), "keep");
    writeFixtureFile(path.join(debugDir, "deps/libdrop-2222222222222222.rlib"), "drop");
    writeFixtureFile(path.join(debugDir, ".fingerprint/keep-1111111111111111/lib-keep"), "keep");
    writeFixtureFile(path.join(debugDir, ".fingerprint/drop-2222222222222222/lib-drop"), "drop");
    writeFixtureFile(path.join(debugDir, "build/script-3333333333333333/build-script-build"), "k");
    writeFixtureFile(path.join(debugDir, "build/script-4444444444444444/out/gen.rs"), "keep-out");
    writeFixtureFile(path.join(debugDir, "build/script-5555555555555555/out/gen.rs"), "drop-out");

    writeFixtureFile(
      path.join(diagnosticsDir, "cargo-units.json"),
      JSON.stringify({
        units: [
          {
            package_id: "keep 0.1.0",
            filenames: ["target/debug/deps/libkeep-1111111111111111.rlib"],
          },
          {
            package_id: "script 0.1.0",
            filenames: ["target/debug/build/script-3333333333333333/build-script-build"],
          },
        ],
      }),
    );
    writeFixtureFile(
      path.join(diagnosticsDir, "build-scripts.json"),
      JSON.stringify({
        schemaVersion: 1,
        outDirs: ["target/debug/build/script-4444444444444444/out"],
      }),
    );

    pruneDebugCache({ targetDir, diagnosticsDir, dryRun: false, log: () => {} });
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

test(
  "pruning a real multi-crate Cargo build removes stale hashes while preserving 100% fresh reuse",
  { skip: !hasCargo },
  () => {
    const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "native-cache-prune-cargo-"));
    try {
      writeFixtureFile(
        path.join(scratch, "Cargo.toml"),
        '[workspace]\nmembers = ["dep", "core", "napi"]\nresolver = "2"\n',
      );
      writeFixtureFile(
        path.join(scratch, "dep/Cargo.toml"),
        '[package]\nname = "dep"\nversion = "0.1.0"\nedition = "2021"\n',
      );
      writeFixtureFile(path.join(scratch, "dep/src/lib.rs"), "pub fn val() -> u32 { 1 }\n");
      writeFixtureFile(
        path.join(scratch, "core/Cargo.toml"),
        '[package]\nname = "core-pkg"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\ndep = { path = "../dep" }\n',
      );
      writeFixtureFile(
        path.join(scratch, "core/build.rs"),
        'fn main() {\n  println!("cargo:rerun-if-changed=build.rs");\n  std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("gen.rs"), "pub const K: u32 = 7;").unwrap();\n}\n',
      );
      writeFixtureFile(
        path.join(scratch, "core/src/lib.rs"),
        'include!(concat!(env!("OUT_DIR"), "/gen.rs"));\npub fn answer() -> u32 { dep::val() + K }\n',
      );
      writeFixtureFile(
        path.join(scratch, "core/src/main.rs"),
        'fn main() { println!("{}", core_pkg::answer()); }\n',
      );
      writeFixtureFile(
        path.join(scratch, "napi/Cargo.toml"),
        '[package]\nname = "napi-pkg"\nversion = "0.1.0"\nedition = "2021"\n[lib]\ncrate-type = ["cdylib"]\n[dependencies]\ncore-pkg = { path = "../core" }\n',
      );
      writeFixtureFile(
        path.join(scratch, "napi/src/lib.rs"),
        'pub extern "C" fn f() -> u32 { core_pkg::answer() }\n',
      );

      const env = { ...process.env, CARGO_INCREMENTAL: "0" };
      const build = () => {
        const res = spawnSync(
          "cargo",
          ["build", "-p", "core-pkg", "-p", "napi-pkg", "--verbose", "--message-format=json-render-diagnostics"],
          { cwd: scratch, env, encoding: "utf8" },
        );
        assert.equal(res.status, 0, res.stderr);
        const diagnosticsDir = path.join(scratch, "target/native-build-diagnostics");
        writeFixtureFile(
          path.join(diagnosticsDir, "cargo-units.json"),
          JSON.stringify(collectCargoUnits(res.stdout, { root: scratch, targetDirectory: "target" })),
        );
        writeFixtureFile(
          path.join(diagnosticsDir, "build-scripts.json"),
          JSON.stringify(collectBuildScripts(res.stdout, { root: scratch, targetDirectory: "target" })),
        );
        writeFixtureFile(path.join(diagnosticsDir, "cargo.log"), res.stderr);
        return collectCargoUnits(res.stdout, { root: scratch, targetDirectory: "target" });
      };

      // Build v0.1.0, then bump dep to v0.2.0 and rebuild so stale v0.1.0 hashes accumulate.
      build();
      writeFixtureFile(
        path.join(scratch, "dep/Cargo.toml"),
        '[package]\nname = "dep"\nversion = "0.2.0"\nedition = "2021"\n',
      );
      build();

      const buildDir = path.join(scratch, "target/debug/build");
      const depHashesBefore = fs.readdirSync(path.join(buildDir, "dep"));
      assert.equal(depHashesBefore.length, 2, "expected stale + active dep hashes before prune");

      const firstPrune = pruneDebugCache({
        targetDir: path.join(scratch, "target"),
        diagnosticsDir: path.join(scratch, "target/native-build-diagnostics"),
        dryRun: false,
        log: () => {},
      });
      assert.ok(firstPrune.stalePaths.length >= 3, "expected stale dep/core/napi hashes to be pruned");
      assert.equal(fs.readdirSync(path.join(buildDir, "dep")).length, 1);

      // Rebuilding right after prune must report 100% fresh units (0 compiled).
      const afterFirst = build();
      assert.equal(afterFirst.counts.compiled, 0, JSON.stringify(afterFirst.units));
      assert.ok(afterFirst.counts.fresh >= 4);

      // Pruning again after an all-fresh build (no --out-dir lines in cargo.log) must keep all units fresh.
      const secondPrune = pruneDebugCache({
        targetDir: path.join(scratch, "target"),
        diagnosticsDir: path.join(scratch, "target/native-build-diagnostics"),
        dryRun: false,
        log: () => {},
      });
      assert.equal(secondPrune.stalePaths.length, 0);
      const afterSecond = build();
      assert.equal(afterSecond.counts.compiled, 0, JSON.stringify(afterSecond.units));
      assert.equal(afterSecond.counts.fresh, afterFirst.counts.fresh);
    } finally {
      fs.rmSync(scratch, { recursive: true, force: true });
    }
  },
);

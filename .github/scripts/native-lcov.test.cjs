const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { test } = require("node:test");
const { exportNativeLcov } = require("./native-lcov.cjs");

const fixtureDir = join(__dirname, "fixtures/export-tests-dir-lcov");

const rustc = (...args) => spawnSync("rustc", args, { encoding: "utf8" });
const sysroot = rustc("--print", "sysroot").stdout?.trim();
const host = rustc("-vV").stdout?.match(/^host: (.+)$/m)?.[1];
const suffix = process.platform === "win32" ? ".exe" : "";
const tools = sysroot && host ? join(sysroot, "lib/rustlib", host, "bin") : "";
const profdata = join(tools, `llvm-profdata${suffix}`);
const cov = join(tools, `llvm-cov${suffix}`);

function runTool(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", ...options });
  assert.equal(result.status, 0, result.stderr || String(result.error));
  return result.stdout;
}

function buildScenario() {
  assert.ok(existsSync(profdata) && existsSync(cov), "requires rustup llvm-tools-preview");
  const temp = mkdtempSync(join(tmpdir(), "nm-native-lcov-"));
  const workspace = join(temp, "no-mistakes");
  const binDir = join(workspace, "target/debug");
  const profrawDir = join(workspace, "target/native-cov");
  cpSync(fixtureDir, workspace, { recursive: true });
  mkdirSync(binDir, { recursive: true });
  mkdirSync(profrawDir, { recursive: true });

  const libBin = join(binDir, `lib_runner${suffix}`);
  const cliBin = join(binDir, `cli_runner${suffix}`);
  const unrelatedBin = join(binDir, `unrelated_runner${suffix}`);
  for (const [src, out] of [
    ["lib_runner.rs", libBin],
    ["cli_runner.rs", cliBin],
    ["unrelated_runner.rs", unrelatedBin],
  ]) {
    runTool("rustc", ["-C", "instrument-coverage", src, "-o", out], { cwd: workspace });
  }

  [libBin, cliBin, unrelatedBin].forEach((bin, index) => {
    runTool(bin, [], {
      env: { ...process.env, LLVM_PROFILE_FILE: join(profrawDir, `run-${index}.profraw`) },
    });
  });

  const manifestPath = join(workspace, "target/native-test-artifacts/manifest.json");
  mkdirSync(join(workspace, "target/native-test-artifacts"), { recursive: true });
  writeFileSync(
    manifestPath,
    JSON.stringify({
      files: [
        { path: `target/debug/unrelated_runner${suffix}` },
        { path: `target/debug/lib_runner${suffix}` },
        { path: `target/debug/cli_runner${suffix}` },
      ],
    }),
  );

  return {
    temp,
    workspace,
    profrawDir,
    manifestPath,
    cliRel: `target/debug/cli_runner${suffix}`,
    unrelatedRel: `target/debug/unrelated_runner${suffix}`,
  };
}

test("rust-archive mode exports merged repo-relative LCOV from manifest objects", () => {
  const scenario = buildScenario();
  try {
    const output = join(scenario.workspace, "target/native-rust-lcov/lcov.info");
    exportNativeLcov(
      "rust-archive",
      "target/native-cov",
      "target/native-test-artifacts/manifest.json",
      "target/native-rust-lcov/lcov.info",
      "crates/no-mistakes",
      scenario.workspace,
    );
    const lcov = readFileSync(output, "utf8");
    const records = lcov
      .split("\n")
      .filter((line) => line.startsWith("SF:"))
      .map((line) => line.slice(3))
      .sort();
    assert.deepEqual(records, [
      "crates/no-mistakes/src/impacted_checks/args.rs",
      "crates/no-mistakes/src/other/util.rs",
      "crates/no-mistakes/src/tests/plan.rs",
    ]);
    assert.match(lcov, /^DA:1,1$/m);
    assert.match(lcov, /^DA:2,1$/m);
    assert.match(lcov, /^DA:5,1$/m);
    assert.match(lcov, /^DA:6,1$/m);
    assert.doesNotMatch(lcov, /runner\.rs/);
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("object mode exports normalized repo-relative LCOV for a single object", () => {
  const scenario = buildScenario();
  try {
    const output = join(scenario.workspace, "target/native-api-lcov/lcov.info");
    exportNativeLcov(
      "object",
      "target/native-cov",
      scenario.cliRel,
      "target/native-api-lcov/lcov.info",
      "crates/no-mistakes",
      scenario.workspace,
    );
    const lcov = readFileSync(output, "utf8");
    assert.equal(lcov.includes("SF:crates/no-mistakes/src/tests/plan.rs"), true);
    assert.equal(lcov.includes("SF:crates/no-mistakes/src/other/util.rs"), false);
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("fails closed on missing profraw, outside objects, or empty scoped LCOV", () => {
  const scenario = buildScenario();
  try {
    const output = join(scenario.workspace, "target/native-lcov/lcov.info");
    assert.throws(
      () =>
        exportNativeLcov(
          "object",
          "target/native-cov",
          scenario.unrelatedRel,
          output,
          "crates/no-mistakes/src/tests",
          scenario.workspace,
        ),
      /no LCOV records under crates\/no-mistakes\/src\/tests/,
    );
    assert.equal(existsSync(output), false);

    const outside = join(scenario.temp, "outside-obj");
    writeFileSync(outside, "");
    const badManifest = join(scenario.workspace, "target/native-test-artifacts/bad.json");
    writeFileSync(badManifest, JSON.stringify({ files: [{ path: "../outside-obj" }] }));
    assert.throws(
      () =>
        exportNativeLcov(
          "rust-archive",
          "target/native-cov",
          badManifest,
          output,
          "crates/no-mistakes",
          scenario.workspace,
        ),
      /outside the workspace/,
    );

    const emptyProfraw = join(scenario.workspace, "target/empty-profraw");
    mkdirSync(emptyProfraw, { recursive: true });
    assert.throws(
      () =>
        exportNativeLcov(
          "object",
          emptyProfraw,
          scenario.cliRel,
          output,
          "crates/no-mistakes",
          scenario.workspace,
        ),
      /no raw Rust coverage profiles/,
    );
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

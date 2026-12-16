// ci-suite: rust-coverage
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import {
  exportTestsDirLcov,
  exportScopedLcov,
  mergeRawProfiles,
} from "./export-tests-dir-lcov.mts";

const fixtureDir = join(import.meta.dirname, "fixtures/export-tests-dir-lcov");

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

function buildInstrumentedScenario() {
  assert.ok(existsSync(profdata) && existsSync(cov), "requires rustup llvm-tools-preview");
  const temp = mkdtempSync(join(tmpdir(), "nm-export-tests-dir-"));
  const workspace = join(temp, "no-mistakes");
  const targetDir = join(workspace, "target/coverage/target");
  const binDir = join(targetDir, "debug");
  cpSync(fixtureDir, workspace, { recursive: true });
  mkdirSync(binDir, { recursive: true });

  const libBin = join(binDir, `lib_runner${suffix}`);
  const cliBin = join(binDir, `no-mistakes${suffix}`);
  const unrelatedBin = join(binDir, `unrelated_runner${suffix}`);
  for (const [src, out] of [
    ["lib_runner.rs", libBin],
    ["cli_runner.rs", cliBin],
    ["unrelated_runner.rs", unrelatedBin],
  ]) {
    runTool("rustc", ["-C", "instrument-coverage", src, "-o", out], { cwd: workspace });
  }

  const rawFiles = [libBin, cliBin, unrelatedBin].map((bin, index) => {
    const raw = join(targetDir, `run-${index}.profraw`);
    runTool(bin, [], { env: { ...process.env, LLVM_PROFILE_FILE: raw } });
    return raw;
  });
  const merged = join(targetDir, "no-mistakes.profdata");
  runTool(profdata, ["merge", "-sparse", ...rawFiles, "-o", merged]);

  const objectsJson = join(workspace, "target/llvm-cov/nextest-objects.json");
  mkdirSync(join(workspace, "target/llvm-cov"), { recursive: true });
  writeFileSync(
    objectsJson,
    JSON.stringify({
      // Place an unrelated binary first to verify multi-object export still loads coverage.
      objects: [unrelatedBin, libBin],
      nonTestObjects: [cliBin],
      response: "target/llvm-cov/nextest-objects.rsp",
    }),
  );
  return { temp, workspace, targetDir, objectsJson, merged, unrelatedBin };
}

test("exports merged LCOV records only for crates/no-mistakes/src/tests across test and CLI binaries", () => {
  const scenario = buildInstrumentedScenario();
  try {
    const output = join(scenario.workspace, "target/llvm-cov/tests-dir.lcov");
    exportTestsDirLcov(scenario.targetDir, scenario.workspace, scenario.objectsJson, output);
    const lcov = readFileSync(output, "utf8");
    const records = lcov
      .split("\n")
      .filter((line) => line.startsWith("SF:"))
      .map((line) => line.slice(3))
      .sort();
    assert.deepEqual(records, [
      `${join(scenario.workspace, "crates/no-mistakes/src/tests")}/../impacted_checks/args.rs`,
      join(scenario.workspace, "crates/no-mistakes/src/tests/plan.rs"),
    ]);
    assert.match(lcov, /^DA:1,1$/m);
    assert.match(lcov, /^DA:2,1$/m);
    assert.match(lcov, /^DA:5,1$/m);
    assert.match(lcov, /^DA:6,1$/m);
    assert.doesNotMatch(lcov, /other\/util\.rs/);
    assert.doesNotMatch(lcov, /runner\.rs/);
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("fails closed on missing profile, outside objects, missing source dir, or empty LCOV export", () => {
  const scenario = buildInstrumentedScenario();
  try {
    const output = join(scenario.workspace, "target/llvm-cov/tests-dir.lcov");

    // Empty LCOV when only an unrelated binary with no src/tests mappings is supplied.
    const unrelatedOnly = join(scenario.workspace, "target/llvm-cov/unrelated-only.json");
    writeFileSync(unrelatedOnly, JSON.stringify({ objects: [scenario.unrelatedBin] }));
    assert.throws(
      () => exportTestsDirLcov(scenario.targetDir, scenario.workspace, unrelatedOnly, output),
      /no LCOV records under crates\/no-mistakes\/src\/tests/,
    );
    assert.equal(existsSync(output), false);

    // Reject binaries outside the target directory.
    const outsideBinary = join(scenario.temp, "outside-bin");
    writeFileSync(outsideBinary, "");
    const outsideJson = join(scenario.workspace, "target/llvm-cov/outside.json");
    writeFileSync(outsideJson, JSON.stringify({ objects: [outsideBinary] }));
    assert.throws(
      () => exportTestsDirLcov(scenario.targetDir, scenario.workspace, outsideJson, output),
      /outside the target/,
    );

    // Missing or empty merged profile fails closed.
    writeFileSync(scenario.merged, "");
    assert.throws(
      () =>
        exportTestsDirLcov(scenario.targetDir, scenario.workspace, scenario.objectsJson, output),
      /merged Rust coverage profile is empty/,
    );
    rmSync(scenario.merged);
    assert.throws(
      () =>
        exportTestsDirLcov(scenario.targetDir, scenario.workspace, scenario.objectsJson, output),
      /merged Rust coverage profile is missing/,
    );
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("scoped LCOV merges raw profiles and reports archived objects without Cargo layout metadata", () => {
  const scenario = buildInstrumentedScenario();
  try {
    rmSync(scenario.merged);
    const output = join(scenario.workspace, "target/llvm-cov/lcov.info");
    exportScopedLcov(scenario.targetDir, scenario.workspace, scenario.objectsJson, output);
    const lcov = readFileSync(output, "utf8");
    assert.match(lcov, /^SF:.*\/crates\/no-mistakes\/src\/tests\/plan\.rs$/m);
    assert.match(lcov, /^DA:1,1$/m);
    assert.match(lcov, /^SF:.*\/crates\/no-mistakes\/src\/other\/util\.rs$/m);
    assert.match(lcov, /^DA:5,1$/m);
    assert.doesNotMatch(lcov, /runner\.rs/);
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("mergeRawProfiles fails closed by default when a corrupt profraw file is present", () => {
  const scenario = buildInstrumentedScenario();
  try {
    rmSync(scenario.merged);
    const corruptFixture = join(fixtureDir, "corrupt.profraw");
    const corruptSize = statSync(corruptFixture).size;
    copyFileSync(corruptFixture, join(scenario.targetDir, "corrupt.profraw"));
    assert.throws(
      () => mergeRawProfiles(scenario.targetDir, scenario.merged),
      new RegExp(`\\(1/4 corrupt profile\\(s\\)\\): corrupt\\.profraw \\(${corruptSize} bytes\\):`),
    );
    assert.equal(existsSync(scenario.merged), false);

    if (process.platform !== "win32") {
      const signalWrapper = join(scenario.temp, "llvm-profdata-signal");
      writeFileSync(
        signalWrapper,
        `#!${process.execPath}\nprocess.kill(process.pid, "SIGTERM");\n`,
      );
      chmodSync(signalWrapper, 0o755);
      assert.throws(
        () =>
          mergeRawProfiles(scenario.targetDir, scenario.merged, {
            ...process.env,
            LLVM_PROFDATA: signalWrapper,
          }),
        /llvm-profdata merge terminated by signal SIGTERM/,
      );
    }
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("CLI rejects missing positional arguments with usage", () => {
  const result = spawnSync(
    process.execPath,
    [join(import.meta.dirname, "export-tests-dir-lcov.mts")],
    { encoding: "utf8" },
  );
  assert.equal(result.status, 1);
  assert.match(result.stderr, /usage: export-tests-dir-lcov\.mts/);
});

test("parallel exports retain both serial LCOV reports and propagate either failure", () => {
  const { temp, workspace, targetDir, objectsJson, merged, unrelatedBin } =
    buildInstrumentedScenario();
  try {
    const script = join(import.meta.dirname, "rust-export-split-lcov.sh");
    const args = ["export", "--format=lcov", `--instr-profile=${merged}`, unrelatedBin];
    const env = {
      ...process.env,
      GITHUB_WORKSPACE: workspace,
      CARGO_LLVM_COV_TARGET_DIR: targetDir,
      LLVM_PROFDATA: profdata,
    };
    const options = { cwd: workspace, env };
    const serial = join(temp, "serial.lcov");
    exportTestsDirLcov(targetDir, workspace, objectsJson, serial);
    const normal = (text) =>
      text.replaceAll(workspace, "<workspace>").split("end_of_record\n").sort();
    const expected = runTool(cov, args, options);
    const actual = runTool(script, args, options);
    assert.deepEqual(normal(actual), normal(expected));
    assert.deepEqual(
      normal(readFileSync(join(workspace, "target/llvm-cov/tests-dir.lcov"), "utf8")),
      normal(readFileSync(serial, "utf8")),
    );
    assert.equal(runTool(script, ["--version"], options), runTool(cov, ["--version"], options));
    assert.notEqual(spawnSync(script, [...args, "--invalid-option"], options).status, 0);
    rmSync(objectsJson);
    assert.notEqual(spawnSync(script, args, options).status, 0);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});

import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import os from "node:os";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import { workflowJob } from "./workflow-contract.mts";
import {
  assertCargoTestsRan,
  assertCliResult,
  cliCargoCommand,
  localMacCliRust,
} from "./smoke.mts";
import { cliCases, cliFixture, cliInvocation } from "./smoke-tests.mts";

const root = path.resolve(import.meta.dirname, "../..");
const read = (file) => readFileSync(path.join(root, file), "utf8");

test("each native CLI Cargo target and selected test case exists", () => {
  const manifest = read("crates/no-mistakes-invocation/Cargo.toml");
  assert.match(manifest, /\[\[test\]\]\nname = "cli_smoke"/);
  assert.ok(existsSync(path.join(root, cliFixture, ".no-mistakes.yml")));
  assert.throws(() => cliCargoCommand("linux"), /unsupported smoke OS/);
  for (const [os, names] of Object.entries(cliCases)) {
    const args = cliCargoCommand(os);
    assert.deepEqual(args.slice(0, 8), [
      "test",
      "--locked",
      "-p",
      "no-mistakes-invocation",
      "--test",
      "cli_smoke",
      "--",
      "--exact",
    ]);
    assert.deepEqual(
      args.slice(8),
      names.map((name) => `cli_invocation::${name}`),
    );
    for (const name of names) assert.ok(read(cliInvocation).includes(`fn ${name}`), name);
  }
});

test("every configured CLI case must pass even when Cargo exits successfully", () => {
  const invocation = cliCargoCommand("macos");
  for (const output of ["running 0 tests\n\ntest result: ok. 0 passed; 0 failed;\n", ""]) {
    assert.throws(() => assertCargoTestsRan(invocation, output, 3), /passed 0 tests, expected 3/);
  }
  for (const output of [
    "running 2 tests\n\ntest result: ok. 2 passed; 0 failed; 0 ignored;\n",
    "running 3 tests\r\n\r\ntest result: ok. 2 passed; 0 failed; 1 ignored;\r\n",
  ])
    assert.throws(() => assertCargoTestsRan(invocation, output, 3), /passed 2 tests, expected 3/);
  assert.doesNotThrow(() =>
    assertCargoTestsRan(invocation, "test result: ok. 3 passed; 0 failed; 0 ignored;\r\n", 3),
  );
  assert.doesNotThrow(() =>
    assertCargoTestsRan(cliCargoCommand("windows"), "test result: ok. 1 passed; 0 failed;\n", 1),
  );
});

test("local macOS smoke isolates the executable and reuses Cargo intermediates", (context) => {
  const target = mkdtempSync(path.join(os.tmpdir(), "smoke-test-"));
  context.after(() => rmSync(target, { recursive: true, force: true }));
  const buildDir = path.join(target, "intermediates");
  const staleEnv = {
    NO_MISTAKES_CLI_BIN: path.join(target, "debug", "no-mistakes"),
    NO_MISTAKES_WORKSPACE_VALIDATION: "1",
  };
  const saved = read("test-cases/native-test-artifacts/messages.jsonl");
  let isolatedTarget;
  function cargoOutput(args, executable) {
    if (args[0] === "metadata")
      return JSON.stringify({ target_directory: target, build_directory: buildDir });
    isolatedTarget = args[args.indexOf("--target-dir") + 1];
    assert.equal(path.dirname(isolatedTarget), target);
    assert.ok(existsSync(isolatedTarget));
    return saved.replace(
      JSON.stringify("/repo/target/debug/no-mistakes"),
      JSON.stringify(executable(isolatedTarget)),
    );
  }
  function runCargo(args, expected, env) {
    if (args[0] === "metadata" || args[0] === "build") {
      if (args[0] === "build") {
        assert.equal(env.CARGO_BUILD_BUILD_DIR, buildDir);
        assert.ok(args.includes("--message-format=json-render-diagnostics"));
      }
      return cargoOutput(args, (dir) => path.join(dir, "debug", "no-mistakes"));
    }
    assert.deepEqual(args, cliCargoCommand("macos"));
    assert.equal(env.NO_MISTAKES_LOCAL_SMOKE, "1");
    assert.equal(
      env.NO_MISTAKES_LOCAL_SMOKE_CLI_BIN,
      path.join(isolatedTarget, "debug", "no-mistakes"),
    );
    assert.equal(env.NO_MISTAKES_CLI_BIN, staleEnv.NO_MISTAKES_CLI_BIN);
    assert.equal(expected, cliCases.macos.length);
    assertCargoTestsRan(args, "test result: ok. 0 passed; 0 failed;", expected);
  }
  assert.throws(() => localMacCliRust(runCargo, staleEnv), /passed 0 tests, expected 3/);
  assert.equal(existsSync(isolatedTarget), false);
  assert.throws(
    () => localMacCliRust((args) => cargoOutput(args, () => staleEnv.NO_MISTAKES_CLI_BIN)),
    /outside its isolated target/,
  );
  assert.equal(existsSync(isolatedTarget), false);
  assert.throws(
    () => localMacCliRust((args) => (args[0] === "metadata" ? cargoOutput(args) : "")),
    /did not report the no-mistakes CLI/,
  );
});

test("local macOS smoke does not reinterpret a resolved build path as a Cargo template", (context) => {
  const target = mkdtempSync(path.join(os.tmpdir(), "smoke-template-"));
  context.after(() => rmSync(target, { recursive: true, force: true }));
  function runCargo(args, _, env) {
    if (args[0] === "metadata")
      return JSON.stringify({
        target_directory: target,
        build_directory: path.join(target, "{literal}"),
      });
    assert.equal(args[0], "build");
    assert.equal(env.CARGO_BUILD_BUILD_DIR, undefined);
    return "";
  }
  assert.throws(() => localMacCliRust(runCargo, {}), /did not report the no-mistakes CLI/);
});

test(
  "local macOS smoke reports a skip without running Cargo on other hosts",
  {
    skip: process.platform === "darwin" ? "Requires a non-macOS host" : false,
  },
  () => {
    const result = spawnSync(
      process.execPath,
      [".github/scripts/smoke.mts", "macos", "local-cli-rust"],
      {
        cwd: root,
        env: { ...process.env, PATH: "" },
        encoding: "utf8",
      },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.equal(
      result.stdout.trim(),
      `SKIP macOS CLI smoke tests require macOS (current host: ${process.platform})`,
    );
  },
);

test("CLI smoke requires the expected finding and the findings exit status", () => {
  const { finding, clean } = JSON.parse(read(".github/scripts/fixtures/smoke-cli-check.json"));
  const stdout = JSON.stringify(finding);
  assert.doesNotThrow(() => assertCliResult({ status: 1, stdout, stderr: "" }));
  assert.throws(
    () => assertCliResult({ status: 0, stdout: JSON.stringify(clean), stderr: "" }),
    /check exited 0/,
  );
  assert.throws(
    () => assertCliResult({ status: 1, stdout: JSON.stringify(clean), stderr: "" }),
    /did not report agents-md-max-size/,
  );
  finding.rules[0].line = 2;
  assert.throws(
    () => assertCliResult({ status: 1, stdout: JSON.stringify(finding), stderr: "" }),
    /did not report agents-md-max-size/,
  );
});

test("native API jobs run the same CLI cases with the platform runtime on every event", () => {
  const source = read(".github/workflows/ci.yml");
  for (const [os, id, binary, flag] of [
    ["macos", "native-api-tests-macos", "no-mistakes", "macos"],
    ["windows", "native-api-tests", "no-mistakes.exe", "windows"],
  ]) {
    const body = workflowJob(source, id);
    assert.ok(body.includes(`needs.changes.outputs.${flag} == 'true'`));
    const step = body
      .split("      - name: Run platform CLI invocation tests\n")[1]
      .split("\n      - ")[0];
    assert.match(step, /NO_MISTAKES_CLI_BIN:/);
    assert.ok(step.includes(`/target/debug/${binary}\n`));
    assert.ok(step.includes(`smoke.mts ${os} cli-rust`));
    assert.match(step, /if: .* !cancelled\(\) && steps\.native-cli\.outcome == 'success'/);
    assert.doesNotMatch(step, /continue-on-error/);
    assert.match(body, /name: Run native CLI smoke test\n +id: native-cli/);
    const upload = body.indexOf("      - name: Upload real N-API test durations\n");
    assert.ok(upload >= 0, `${id} requires the API duration upload`);
    for (const name of [
      "Run CLI check on a saved fixture",
      "Install Rust for CLI invocation tests",
      "Run platform CLI invocation tests",
    ]) {
      assert.ok(body.indexOf(`      - name: ${name}\n`) > upload, `${name} follows the upload`);
    }
    const toolchain = body
      .split("      - name: Install Rust for CLI invocation tests\n")[1]
      .split("\n      - ")[0];
    assert.match(toolchain, /!cancelled\(\) && steps\.native-cli\.outcome == 'success'/);
    assert.match(step, /steps\.cli-rust-toolchain\.outcome == 'success'/);
    assert.match(
      body,
      /id: native-rust-toolchain\n +if: .*steps\.build-artifact-source\.outputs\.reuse != 'true'/,
    );
    assert.match(toolchain, /steps\.build-artifact-source\.outputs\.reuse == 'true'/);
    assert.match(step, /steps\.build-artifact-source\.outputs\.reuse != 'true' \|\|/);
    assert.ok(body.includes(`smoke.mts ${os} cli ./target/debug/${binary}`));
  }
});

test("smoke CLI rejects unknown mode with usage", () => {
  const result = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "smoke.mts"), "linux", "unknown"],
    { encoding: "utf8" },
  );
  assert.equal(result.status, 1);
  assert.match(result.stderr, /usage: smoke\.mts/);
});

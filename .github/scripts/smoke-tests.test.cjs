const assert = require("node:assert/strict");
const { existsSync, readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const { workflowJob } = require("./workflow-contract.cjs");
const { assertCargoTestsRan, assertCliResult, cliCargoCommand, localMacCliRust } = require("./smoke.cjs");
const { cliCases, cliFixture, cliInvocation } = require("./smoke-tests.cjs");

const root = path.resolve(__dirname, "../..");
const read = (file) => readFileSync(path.join(root, file), "utf8");

test("each native CLI Cargo target and selected test case exists", () => {
  const manifest = read("crates/no-mistakes-invocation/Cargo.toml");
  assert.match(manifest, /\[\[test\]\]\nname = "cli_smoke"/);
  assert.ok(existsSync(path.join(root, cliFixture, ".no-mistakes.yml")));
  assert.throws(() => cliCargoCommand("linux"), /unsupported smoke OS/);
  for (const [os, names] of Object.entries(cliCases)) {
    const args = cliCargoCommand(os);
    assert.deepEqual(args.slice(0, 8), [
      "test", "--locked", "-p", "no-mistakes-invocation", "--test", "cli_smoke", "--", "--exact",
    ]);
    assert.deepEqual(args.slice(8), names.map((name) => `cli_invocation::${name}`));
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

test("local macOS smoke uses the reported build even with an inherited CLI path", () => {
  const executable = "/checkout/cache/debug/no-mistakes";
  const staleEnv = { NO_MISTAKES_CLI_BIN: "/other/checkout/target/debug/no-mistakes" };
  const artifact = JSON.stringify({
    reason: "compiler-artifact",
    target: { name: "no-mistakes", kind: ["bin"] },
    executable,
  });
  function runCargo(args, expected, env) {
    if (args[0] === "build") {
      assert.ok(args.includes("--message-format=json-render-diagnostics"));
      return artifact;
    }
    assert.deepEqual(args, cliCargoCommand("macos"));
    assert.equal(env.NO_MISTAKES_CLI_BIN, executable);
    assert.equal(expected, cliCases.macos.length);
    assertCargoTestsRan(args, "test result: ok. 0 passed; 0 failed;", expected);
  }
  assert.throws(() => localMacCliRust(runCargo, staleEnv), /passed 0 tests, expected 3/);
  assert.throws(() => localMacCliRust(() => "", staleEnv), /did not report the no-mistakes CLI/);
});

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
    assert.ok(step.includes(`smoke.cjs ${os} cli-rust`));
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
    assert.ok(body.includes(`smoke.cjs ${os} cli ./target/debug/${binary}`));
  }
});

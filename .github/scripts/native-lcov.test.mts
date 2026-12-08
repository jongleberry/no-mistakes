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
import { exportNativeLcov } from "./native-lcov.mts";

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

function buildScenario() {
  assert.ok(existsSync(profdata) && existsSync(cov), "requires rustup llvm-tools-preview");
  const temp = mkdtempSync(join(tmpdir(), "nm-native-lcov-"));
  const workspace = join(temp, "no-mistakes");
  const binDir = join(workspace, "target/debug");
  const profrawDir = join(workspace, "target/native-cov");
  cpSync(fixtureDir, workspace, { recursive: true });
  mkdirSync(binDir, { recursive: true });
  mkdirSync(profrawDir, { recursive: true });

  const names = ["unrelated_runner", "lib_runner", "cli_runner"];
  names.forEach((name, index) => {
    const out = join(binDir, `${name}${suffix}`);
    runTool("rustc", ["-C", "instrument-coverage", `${name}.rs`, "-o", out], { cwd: workspace });
    runTool(out, [], {
      env: { ...process.env, LLVM_PROFILE_FILE: join(profrawDir, `run-${index}.profraw`) },
    });
  });

  const manifestPath = join(workspace, "target/native-test-artifacts/manifest.json");
  mkdirSync(join(workspace, "target/native-test-artifacts"), { recursive: true });
  writeFileSync(
    manifestPath,
    JSON.stringify({ files: names.map((name) => ({ path: `target/debug/${name}${suffix}` })) }),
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
    for (const pattern of [/^DA:1,1$/m, /^DA:2,1$/m, /^DA:5,1$/m, /^DA:6,1$/m])
      assert.match(lcov, pattern);
    assert.doesNotMatch(lcov, /runner\.rs/);
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("object mode exports normalized repo-relative LCOV for a single object", () => {
  const scenario = buildScenario();
  try {
    const output = join(scenario.workspace, "target/native-api-lcov/lcov.info");
    const cli = join(import.meta.dirname, "native-lcov.mts");
    runTool(
      process.execPath,
      [
        cli,
        "object",
        "target/native-cov",
        scenario.cliRel,
        "target/native-api-lcov/lcov.info",
        "crates/no-mistakes",
      ],
      { cwd: scenario.workspace },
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
    writeFileSync(join(scenario.temp, "outside-obj"), "");
    const badManifest = join(scenario.workspace, "target/native-test-artifacts/bad.json");
    writeFileSync(badManifest, JSON.stringify({ files: [{ path: "../outside-obj" }] }));
    const emptyProfraw = join(scenario.workspace, "target/empty-profraw");
    mkdirSync(emptyProfraw, { recursive: true });

    const cases = [
      [
        [
          "object",
          "target/native-cov",
          scenario.unrelatedRel,
          output,
          "crates/no-mistakes/src/tests",
        ],
        /no LCOV records under crates\/no-mistakes\/src\/tests/,
      ],
      [
        ["rust-archive", "target/native-cov", badManifest, output, "crates/no-mistakes"],
        /outside the workspace/,
      ],
      [
        ["object", emptyProfraw, scenario.cliRel, output, "crates/no-mistakes"],
        /no raw Rust coverage profiles/,
      ],
      [
        ["object", "target/native-cov", scenario.cliRel, output, "crates/missing"],
        /source directory is missing/,
      ],
      [
        ["object", "target/no-profraw", scenario.cliRel, output, "crates/no-mistakes"],
        /profile directory is missing/,
      ],
    ];
    for (const [args, pattern] of cases) {
      assert.throws(() => exportNativeLcov(...args, scenario.workspace), pattern);
    }
    assert.equal(existsSync(output), false);

    writeFileSync(badManifest, JSON.stringify({ files: [] }));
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
      /no coverage objects/,
    );
    const cliBad = spawnSync(process.execPath, [join(import.meta.dirname, "native-lcov.mts"), "bad"], {
      encoding: "utf8",
    });
    assert.equal(cliBad.status, 1);
    assert.match(cliBad.stderr, /usage: native-lcov\.mts/);
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

test("drops and warns on corrupt profraw files when valid profiles remain, and fails closed when all are corrupt", () => {
  const scenario = buildScenario();
  try {
    const corruptFixture = join(fixtureDir, "corrupt.profraw");
    const corruptSize = statSync(corruptFixture).size;
    copyFileSync(corruptFixture, join(scenario.profrawDir, "corrupt.profraw"));

    const output = join(scenario.workspace, "target/native-rust-lcov/lcov.info");
    const originalError = console.error;
    const messages = [];
    console.error = (...args) => messages.push(args.join(" "));
    let result;
    try {
      result = exportNativeLcov(
        "rust-archive",
        "target/native-cov",
        "target/native-test-artifacts/manifest.json",
        "target/native-rust-lcov/lcov.info",
        "crates/no-mistakes",
        scenario.workspace,
        { ...process.env, GITHUB_ACTIONS: "false" },
      );
    } finally {
      console.error = originalError;
    }
    assert.equal(result.corrupt.length, 1);
    assert.equal(result.corrupt[0].name, "corrupt.profraw");
    assert.equal(result.corrupt[0].size, corruptSize);
    assert.ok(
      messages.some((line) =>
        line.startsWith(
          `Warning: corrupt native coverage profile corrupt.profraw (${corruptSize} bytes):`,
        ),
      ),
    );
    assert.equal(
      messages.some((line) => line.includes("::warning")),
      false,
    );
    const lcov = readFileSync(output, "utf8");
    assert.equal(lcov.includes("SF:crates/no-mistakes/src/tests/plan.rs"), true);

    const cliOutput = join(scenario.workspace, "target/native-cli-corrupt-lcov/lcov.info");
    const cliResult = spawnSync(
      process.execPath,
      [
        join(import.meta.dirname, "native-lcov.mts"),
        "rust-archive",
        "target/native-cov",
        "target/native-test-artifacts/manifest.json",
        "target/native-cli-corrupt-lcov/lcov.info",
        "crates/no-mistakes",
      ],
      {
        cwd: scenario.workspace,
        env: { ...process.env, GITHUB_ACTIONS: "true" },
        encoding: "utf8",
      },
    );
    assert.equal(cliResult.status, 0, cliResult.stderr);
    assert.match(
      cliResult.stderr,
      new RegExp(
        `Warning: corrupt native coverage profile corrupt\\.profraw \\(${corruptSize} bytes\\):`,
      ),
    );
    assert.match(
      cliResult.stderr,
      new RegExp(
        `::warning title=Corrupt native coverage profile::corrupt native coverage profile corrupt\\.profraw \\(${corruptSize} bytes\\):`,
      ),
    );
    assert.equal(
      readFileSync(cliOutput, "utf8").includes("SF:crates/no-mistakes/src/tests/plan.rs"),
      true,
    );

    const allCorruptDir = join(scenario.workspace, "target/all-corrupt-cov");
    mkdirSync(allCorruptDir, { recursive: true });
    copyFileSync(corruptFixture, join(allCorruptDir, "corrupt.profraw"));
    const failedOutput = join(scenario.workspace, "target/all-corrupt-lcov/lcov.info");
    assert.throws(
      () =>
        exportNativeLcov(
          "rust-archive",
          "target/all-corrupt-cov",
          "target/native-test-artifacts/manifest.json",
          "target/all-corrupt-lcov/lcov.info",
          "crates/no-mistakes",
          scenario.workspace,
          { ...process.env, GITHUB_ACTIONS: "false" },
        ),
      new RegExp(`corrupt\\.profraw \\(${corruptSize} bytes\\)`),
    );
    assert.equal(existsSync(failedOutput), false);

    if (process.platform !== "win32") {
      // Simulate a profile whose header passes `show` but whose counters fail strict `merge`.
      const badCounter = join(scenario.workspace, "target/bad-counter-cov");
      mkdirSync(badCounter, { recursive: true });
      copyFileSync(join(scenario.profrawDir, "run-1.profraw"), join(badCounter, "run-1.profraw"));
      copyFileSync(
        join(scenario.profrawDir, "run-2.profraw"),
        join(badCounter, "corrupt-counter.profraw"),
      );
      const wrapper = join(scenario.temp, "llvm-profdata-counter-wrapper");
      writeFileSync(
        wrapper,
        `#!${process.execPath}
import { spawnSync } from "node:child_process";
const args = process.argv.slice(2);
if (args[0] === "merge" && args.some((a) => a.endsWith("corrupt-counter.profraw"))) {
  console.error("warning: corrupt-counter.profraw: malformed instrumentation profile data: counter out of range");
  process.exit(1);
}
const res = spawnSync(${JSON.stringify(profdata)}, args, { stdio: "inherit" });
process.exit(res.status ?? 1);
`,
      );
      chmodSync(wrapper, 0o755);
      const recovered = exportNativeLcov(
        "rust-archive",
        "target/bad-counter-cov",
        "target/native-test-artifacts/manifest.json",
        "target/bad-counter-lcov/lcov.info",
        "crates/no-mistakes",
        scenario.workspace,
        { ...process.env, GITHUB_ACTIONS: "false", LLVM_PROFDATA: wrapper },
      );
      assert.equal(recovered.corrupt.length, 1);
      assert.equal(recovered.corrupt[0].name, "corrupt-counter.profraw");
      assert.match(recovered.corrupt[0].error, /counter out of range/);
    }
  } finally {
    rmSync(scenario.temp, { recursive: true, force: true });
  }
});

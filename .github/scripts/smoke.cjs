const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { mkdirSync, mkdtempSync, rmSync } = require("node:fs");
const { cargoArtifact } = require("./native-test-artifacts.cjs");
const { cliFixture, cliCases } = require("./smoke-tests.cjs");

const root = path.resolve(__dirname, "../..");

function cliCargoCommand(os) {
  const cases = cliCases[os];
  if (!Array.isArray(cases)) throw new Error(`unsupported smoke OS: ${os}`);
  if (cases.length === 0) throw new Error(`no CLI invocation tests configured for ${os}`);
  return [
    "test",
    "--locked",
    "-p",
    "no-mistakes-invocation",
    "--test",
    "cli_smoke",
    "--",
    "--exact",
    ...cases.map((name) => `cli_invocation::${name}`),
  ];
}

function assertCargoTestsRan(args, output, expected) {
  const passed = Number(output.match(/^test result: ok\. (\d+) passed;/m)?.[1] ?? 0);
  if (passed !== expected)
    throw new Error(`cargo ${args.join(" ")} passed ${passed} tests, expected ${expected}`);
}

function cargo(args, expected, env = process.env) {
  const result = spawnSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, env });
  if (result.error) throw result.error;
  if (expected !== undefined || result.status !== 0) process.stdout.write(result.stdout);
  process.stderr.write(result.stderr);
  if (result.status !== 0) throw new Error(`cargo ${args[0]} failed: ${result.status}`);
  if (expected !== undefined) assertCargoTestsRan(args, result.stdout, expected);
  return result.stdout;
}

function localMacCliRust(runCargo = cargo, env = process.env) {
  const { target_directory: targetDir, build_directory: buildDir } = JSON.parse(
    runCargo(["metadata", "--locked", "--no-deps", "--format-version", "1"], undefined, env),
  );
  mkdirSync(targetDir, { recursive: true });
  const isolatedTarget = mkdtempSync(path.join(targetDir, "cli-smoke-"));
  const buildEnv = /[{}]/.test(buildDir) ? env : { ...env, CARGO_BUILD_BUILD_DIR: buildDir };
  try {
    const output = runCargo(
      [
        "build",
        "--locked",
        "-p",
        "no-mistakes",
        "--bin",
        "no-mistakes",
        "--target-dir",
        isolatedTarget,
        "--message-format=json-render-diagnostics",
      ],
      undefined,
      buildEnv,
    );
    for (const line of output.split(/\r?\n/)) {
      const artifact = cargoArtifact(line);
      if (artifact?.name === "no-mistakes" && artifact.kind.includes("bin")) {
        const relative = path.relative(isolatedTarget, artifact.executable);
        if (
          !relative ||
          path.isAbsolute(relative) ||
          relative === ".." ||
          relative.startsWith(`..${path.sep}`)
        )
          throw new Error("cargo build reported a CLI executable outside its isolated target");
        return runCargo(cliCargoCommand("macos"), cliCases.macos.length, {
          ...env,
          NO_MISTAKES_LOCAL_SMOKE: "1",
          NO_MISTAKES_LOCAL_SMOKE_CLI_BIN: artifact.executable,
        });
      }
    }
    throw new Error("cargo build did not report the no-mistakes CLI executable");
  } finally {
    rmSync(isolatedTarget, { recursive: true, force: true });
  }
}

function assertCliResult({ status, stdout, stderr }) {
  if (status !== 1)
    throw new Error(`check exited ${status}, expected a finding. ${stderr}`.trimEnd());
  const report = JSON.parse(stdout);
  const found =
    Array.isArray(report?.rules) &&
    report.rules.some(
      (finding) =>
        finding?.rule === "agents-md-max-size" &&
        finding.file === "AGENTS.md" &&
        finding.line === 1,
    );
  if (!found) throw new Error(`check did not report agents-md-max-size at AGENTS.md:1\n${stdout}`);
}

function cli(binary) {
  const result = spawnSync(
    binary,
    ["check", "--format", "json", "--root", path.join(root, cliFixture)],
    { cwd: root, encoding: "utf8" },
  );
  if (result.error) throw result.error;
  assertCliResult(result);
}

function main(os, mode, argument) {
  if (mode === "cli") return cli(argument);
  if (mode === "cli-rust") return cargo(cliCargoCommand(os), cliCases[os].length);
  if (os === "macos" && mode === "local-cli-rust") {
    if (process.platform !== "darwin") {
      console.log(`SKIP macOS CLI smoke tests require macOS (current host: ${process.platform})`);
      return;
    }
    return localMacCliRust();
  }
  throw new Error("usage: smoke.cjs <macos|windows> <cli <binary>|cli-rust|local-cli-rust>");
}

if (require.main === module) {
  try {
    main(process.argv[2], process.argv[3], process.argv[4]);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

module.exports = { assertCargoTestsRan, assertCliResult, cliCargoCommand, localMacCliRust };

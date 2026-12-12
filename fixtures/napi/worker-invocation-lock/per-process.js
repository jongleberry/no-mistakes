const assert = require("node:assert/strict");
const { execFileSync, fork } = require("node:child_process");
const { once } = require("node:events");
const { mkdirSync, readFileSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const {
  configureCompiledApiEnvironment,
} = require("../../../tests/js/compiled-api-environment.js");
const { withDeadline } = require("../../../tests/js/child-deadlines.js");

const cliEnv = { ...process.env };
// Exercise the compiled CLI's test isolation on Linux too.
configureCompiledApiEnvironment({
  platform: process.platform === "linux" ? "darwin" : process.platform,
  env: cliEnv,
});
delete process.env["CARGO_BIN_EXE_no-mistakes"];
// Native calls and the CLI share one explicit lock directory. A CLI that ignores
// the test marker must open the same lock file as the native side, so marker
// regressions surface as contention instead of passing vacuously.
const lockDirectory = join(tmpdir(), "no-mistakes-invocation-lock");
mkdirSync(lockDirectory, { recursive: true });
process.env.NO_MISTAKES_LOCK_DIR = lockDirectory;
cliEnv.NO_MISTAKES_LOCK_DIR = lockDirectory;

function cliDependencies(cli, args, environment) {
  return execFileSync(cli, args, {
    env: environment,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });
}

async function main() {
  const api = require("../../../packages/no-mistakes/index.js");
  const root = join(__dirname, "../real-addon-dependencies");
  const expected = JSON.parse(
    readFileSync(join(__dirname, "../real-addon-dependencies/expected.json"), "utf8"),
  );
  const options = { root, files: ["entry.ts"], relationships: ["import"], failOnLock: true };
  assert.deepEqual(await api.dependencies(options), expected);
  const holder = fork(
    join(__dirname, "../planning-artifact-lock/hold.js"),
    [join(lockDirectory, "invocation.lock")],
    { env: process.env, stdio: ["ignore", "ignore", "inherit", "ipc"] },
  );
  const exited = once(holder, "exit");
  try {
    const [message] = await withDeadline(
      Promise.race([
        once(holder, "message"),
        exited.then(([code, signal]) => {
          throw new Error(`lock holder exited before acquiring: ${code}/${signal}`);
        }),
      ]),
      5_000,
      "lock holder acquisition",
    );
    assert.equal(message, "locked");
    await assert.rejects(
      api.dependencies(options),
      /another no-mistakes invocation is already running/,
    );
    const cli = cliEnv["CARGO_BIN_EXE_no-mistakes"];
    const args = [
      "dependencies",
      "entry.ts",
      "--root",
      root,
      "--relationship",
      "import",
      "--format",
      "json",
      "--fail-on-lock",
    ];
    const stdout = cliDependencies(cli, args, cliEnv);
    assert.deepEqual(JSON.parse(stdout), expected);
    // Mutation check: without the test marker the CLI must observe the shared
    // lock and contend, proving the isolation assertion above is not vacuous.
    const unmarked = { ...cliEnv };
    delete unmarked["CARGO_BIN_EXE_no-mistakes"];
    let contention = null;
    try {
      cliDependencies(cli, args, unmarked);
    } catch (error) {
      contention = error;
    }
    const output = `${contention?.stderr ?? ""}${contention?.stdout ?? ""}${contention?.message ?? ""}`;
    assert.match(output, /another no-mistakes invocation is already running/);
    holder.send("release");
    assert.deepEqual(await withDeadline(exited, 5_000, "lock holder exit"), [0, null]);
    assert.deepEqual(await api.dependencies(options), expected);
    process.send({ success: true });
    process.disconnect();
  } finally {
    holder.kill();
    await withDeadline(exited, 5_000, "lock holder termination");
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
  if (process.connected) process.disconnect();
});

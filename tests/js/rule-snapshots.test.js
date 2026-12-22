const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = globalThis.test || require("node:test").test;

const summary = (passed) =>
  `test result: ok. ${passed} passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 0.00s\n`;

async function run(argv, result) {
  const { main } = await import("../../scripts/rule-snapshots.mjs");
  const calls = [];
  let stderr = "";
  const code = main(argv, {
    runner: (command, args) => {
      calls.push([command, ...args]);
      return result;
    },
    stdout: { write: () => {} },
    stderr: { write: (chunk) => (stderr += chunk) },
  });
  return { code, calls, stderr };
}

test("rule-snapshots runs the filter in every suite and passes when any test ran", async () => {
  const { code, calls } = await run(["--", "postgres_no_offset", "--exact"], {
    status: 0,
    stdout: summary(0) + summary(1),
  });
  assert.equal(code, 0);
  assert.deepEqual(calls, [
    [
      "cargo",
      "test",
      "--locked",
      "-p",
      "no-mistakes",
      "--test",
      "suite_*",
      "--",
      "postgres_no_offset",
      "--exact",
    ],
  ]);
});

test("rule-snapshots fails when the filter runs zero tests in every suite", async () => {
  const { code, stderr } = await run(["no_such_test"], {
    status: 0,
    stdout: summary(0) + summary(0),
  });
  assert.equal(code, 1);
  assert.match(stderr, /filter "no_such_test" ran 0 tests/);
});

test("rule-snapshots keeps the cargo exit status and reports a failed spawn", async () => {
  assert.equal((await run(["filter"], { status: 101, stdout: "" })).code, 101);
  const failed = await run(["filter"], { error: new Error("spawn cargo ENOENT") });
  assert.equal(failed.code, 1);
  assert.match(failed.stderr, /failed to run cargo: spawn cargo ENOENT/);
});

test("rule-snapshots requires a filter", async () => {
  const { code, calls, stderr } = await run(["--"], { status: 0, stdout: "" });
  assert.equal(code, 2);
  assert.deepEqual(calls, []);
  assert.match(stderr, /usage: pnpm run snapshots/);
});

test("rule-snapshots runs when its checkout is reached through a symlink", () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "rule-snapshots-"));
  try {
    const checkout = path.join(directory, "checkout");
    fs.symlinkSync(path.resolve(__dirname, "../.."), checkout, "dir");
    const result = spawnSync(
      process.execPath,
      [path.join(checkout, "scripts/rule-snapshots.mjs")],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 2, result.stderr);
    assert.match(result.stderr, /usage: pnpm run snapshots/);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

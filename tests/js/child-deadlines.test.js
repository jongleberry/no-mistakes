const assert = require("node:assert/strict");
const { fork } = require("node:child_process");
const { once } = require("node:events");
const { existsSync, mkdtempSync, readFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const { forkOptions, terminateTree, withDeadline } = require("./child-deadlines.js");

function alive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

function pause(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitForFile(path, ms) {
  const started = Date.now();
  while (!existsSync(path)) {
    assert.ok(Date.now() - started < ms, `${path} did not appear within ${ms}ms`);
    await pause(25);
  }
}

test("withDeadline rejects when the event never arrives", async () => {
  const scratch = mkdtempSync(join(tmpdir(), "no-mistakes-deadline-event-"));
  const child = fork(
    join(__dirname, "../../fixtures/napi/stalled-fixture/grandchild.js"),
    [join(scratch, "grandchild.pid")],
    forkOptions(process.env),
  );
  try {
    await assert.rejects(
      withDeadline(once(child, "message"), 200, "stalled message"),
      /stalled message did not arrive within 200ms/,
    );
  } finally {
    await terminateTree(child);
    rmSync(scratch, { recursive: true, force: true });
  }
});

test(
  "teardown terminates and reaps a stalled fixture and its grandchild",
  { timeout: 20_000 },
  async () => {
    const scratch = mkdtempSync(join(tmpdir(), "no-mistakes-deadline-"));
    const pidFile = join(scratch, "grandchild.pid");
    const child = fork(
      join(__dirname, "../../fixtures/napi/stalled-fixture/parent.js"),
      [],
      forkOptions({ ...process.env, STALLED_PID_FILE: pidFile, STALLED_IGNORE_SIGTERM: "1" }),
    );
    const exited = once(child, "exit").catch(() => null);
    let grandchild = null;
    try {
      await waitForFile(pidFile, 5_000);
      grandchild = Number(readFileSync(pidFile, "utf8"));
      assert.ok(alive(grandchild), "grandchild is alive before teardown");

      await terminateTree(child, exited, 500);

      assert.ok(
        child.exitCode !== null || child.signalCode !== null,
        "stalled fixture is reaped before scratch removal",
      );
      assert.equal(
        alive(grandchild),
        false,
        "grandchild lock holder is reaped before scratch removal",
      );
    } finally {
      if (grandchild && alive(grandchild)) {
        try {
          process.kill(grandchild, "SIGKILL");
        } catch {}
      }
      if (child.exitCode === null && child.signalCode === null) {
        child.kill("SIGKILL");
        await withDeadline(exited, 1_000, "stalled fixture cleanup").catch(() => null);
      }
      rmSync(scratch, { recursive: true, force: true });
    }
  },
);

import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const script = path.join(import.meta.dirname, "with-resource-samples.sh");
const env = { ...process.env, RESOURCE_SAMPLE_INTERVAL_SECONDS: "0.2" };

test("requires a command", () => {
  const result = spawnSync("bash", [script], { encoding: "utf8", env });

  assert.equal(result.status, 2);
  assert.match(result.stderr, /Usage:/);
});

test("preserves the command's output and exit status", () => {
  const result = spawnSync("bash", [script, "bash", "-c", "echo built; exit 7"], {
    encoding: "utf8",
    env,
  });

  assert.equal(result.status, 7, result.stderr);
  assert.match(result.stdout, /^built$/m);
  assert.match(
    result.stdout,
    /\[resources\] \S+ start mem_available_mib=\S+ swap_free_mib=\S+ disk_available_mib=\S+ oom_kills=\S+ memory_full_avg10=\S+ top_rss=\S+/,
  );
  assert.match(result.stdout, /\[resources\] \S+ exit-7 /);
  assert.match(result.stdout, /\[resources\] peak-lower-bound peak_used_mib=\d+ peak_top_rss_mib=\d+ samples=\d+/);
});

test("samples while the command runs", { timeout: 15000 }, async (t) => {
  const keepRunning = mkdtempSync(path.join(tmpdir(), "resource-samples-"));
  const stopCommand = () => rmSync(keepRunning, { recursive: true, force: true });
  t.signal.addEventListener("abort", stopCommand);
  const command = ["bash", "-c", 'while [ -d "$1" ]; do sleep 0.05; done', "_", keepRunning];
  const child = spawn("bash", [script, ...command], { env, stdio: ["ignore", "pipe", "inherit"] });
  try {
    let stdout = "";
    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (chunk) => {
      stdout += chunk;
      if (/\[resources\] \S+ running /.test(stdout)) {
        stopCommand();
      }
    });

    const status = await new Promise((resolve) => child.on("close", (code) => resolve(code)));

    assert.equal(status, 0);
    assert.match(stdout, /\[resources\] \S+ running [\s\S]*\[resources\] \S+ exit-0 /);
  } finally {
    stopCommand();
  }
});

test("logs a final sample and forwards SIGTERM to the command", async () => {
  const child = spawn("bash", [script, "sleep", "30"], { env, stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  child.stdout.setEncoding("utf8");
  child.stdout.on("data", (chunk) => {
    stdout += chunk;
    if (stdout.includes(" running ")) {
      child.kill("SIGTERM");
    }
  });

  const status = await new Promise((resolve) => child.on("exit", (code) => resolve(code)));

  assert.equal(status, 143);
  assert.match(stdout, /\[resources\] \S+ received-sigterm /);
});

test("repeated SIGTERM during shutdown does not wedge the wrapper", { timeout: 15000 }, async () => {
  const child = spawn("bash", [script, "sleep", "30"], { env, stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  child.stdout.setEncoding("utf8");
  child.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  const exited = new Promise((resolve) => child.on("exit", (code) => resolve(code)));
  let burst;
  try {
    const deadline = Date.now() + 10000;
    while (!stdout.includes(" running ") && Date.now() < deadline)
      await new Promise((resolve) => setTimeout(resolve, 20));
    burst = setInterval(() => child.kill("SIGTERM"), 2);
    burst.unref();
    const wedged = new Promise((resolve) => setTimeout(resolve, 8000, "wedged").unref());
    assert.equal(await Promise.race([exited, wedged]), 143);
  } finally {
    clearInterval(burst);
    child.kill("SIGKILL");
  }
});

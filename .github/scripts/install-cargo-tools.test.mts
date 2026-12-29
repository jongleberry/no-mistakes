import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { countLines, root, runInstall } from "./install-cargo-tools.mts";
import { parse } from "yaml";

const sharedInstall = "./.github/actions/install-cargo-tools";

test("workflows use the shared retried cargo tool install", () => {
  const workflowDir = path.join(root, ".github/workflows");
  const direct = [];
  const shared = [];
  for (const file of fs.readdirSync(workflowDir).filter((name) => name.endsWith(".yml"))) {
    const workflow = parse(fs.readFileSync(path.join(workflowDir, file), "utf8"));
    for (const [jobName, job] of Object.entries(workflow.jobs ?? {})) {
      for (const step of job.steps ?? []) {
        const where = `${file}:${jobName}:${step.name}`;
        if (step.uses?.startsWith("taiki-e/install-action@")) direct.push(where);
        if (step.uses === sharedInstall) shared.push({ where, step, job });
      }
    }
  }
  assert.deepEqual(direct, [], "install-action must go through the shared retried install");
  assert.equal(shared.length, 17, "every current cargo tool install must use the shared action");
  const installer = fs.readFileSync(path.join(root, ".github/actions/install-cargo-tools/install.sh"), "utf8");
  const helper = fs.readFileSync(
    path.join(root, ".github/actions/download-tool.sh"),
    "utf8",
  );
  const maxAttempts = Number(helper.match(/^max_attempts=(\d+)$/m)?.[1]);
  const maxTime = Number(helper.match(/--max-time (\d+)/)?.[1]);
  const retryDelays = helper
    .match(/^retry_delays=\(([^)]+)\)$/m)?.[1]
    .split(/\s+/)
    .map(Number);
  assert.equal(maxAttempts, 5);
  assert.deepEqual(retryDelays, [5, 15, 30, 60]);
  assert.equal(maxTime, 35);
  const retrySleep = retryDelays.reduce((total, delay) => total + delay, 0);
  for (const { where, step, job } of shared) {
    assert.match(
      String(job["runs-on"]),
      /ubuntu/,
      `${where} runs on the installer's supported Linux image`,
    );
    assert.equal(typeof step["timeout-minutes"], "number", `${where} keeps a step deadline`);
    assert.match(step.with?.tool ?? "", /cargo-(nextest|llvm-cov)@\d+\.\d+\.\d+/, where);
    const specs = step.with.tool.split(",");
    const stepLimit = specs.length > 1 ? 10 : 5;
    assert.ok(step["timeout-minutes"] <= stepLimit, `${where} keeps a short step deadline`);
    const installBudget = specs.length * (maxAttempts * maxTime + retrySleep + 15);
    assert.ok(
      step["timeout-minutes"] * 60 >= installBudget,
      `${where} leaves room for the installer's bounded retries`,
    );
    for (const spec of specs) {
      const [tool, version] = spec.split("@");
      assert.ok(
        installer.includes(`${tool}:${version}:`),
        `${spec} used by ${where} needs a pinned checksum`,
      );
    }
  }
});

test("install retries a stalled download with a short per-attempt bound", () => {
  const { directory, run, calls, githubPath } = runInstall({ curlFailures: 1 });
  assert.equal(run.status, 0, run.stderr);
  const attempts = countLines(calls, "curl ");
  assert.equal(attempts.length, 2, calls);
  assert.match(attempts[0], /--connect-timeout 10/);
  assert.match(attempts[0], /--speed-time 10/);
  assert.match(attempts[0], /--speed-limit 524288/);
  assert.match(attempts[0], /--max-time 35/);
  assert.deepEqual(countLines(calls, "sleep "), ["sleep 5"]);
  assert.match(calls, /checksum [a-f0-9]{64} /);
  assert.deepEqual(countLines(calls, "counts "), ["counts curl=2 checksum=1 tar=1"]);
  const binary = path.join(directory, "cargo-tools/bin/cargo-nextest");
  assert.ok(fs.existsSync(binary), "nextest is installed");
  fs.accessSync(binary, fs.constants.X_OK);
  assert.equal(fs.readFileSync(githubPath, "utf8").trim(), path.dirname(binary));
});

test("install retries a checksum mismatch before extracting", () => {
  const { run, calls } = runInstall({ checksumFailures: 1 });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(countLines(calls, "curl ").length, 2, calls);
  const expected = countLines(calls, "checksum ")[0].split(" ")[1];
  assert.ok(run.stderr.includes(`expected ${expected}, actual ${"0".repeat(64)}`), run.stderr);
  assert.deepEqual(countLines(calls, "counts "), ["counts curl=2 checksum=2 tar=1"]);
});

test("install stops after the bounded attempts without extracting", () => {
  const { run, calls } = runInstall({ curlFailures: 5 });
  assert.notEqual(run.status, 0);
  assert.equal(countLines(calls, "curl ").length, 5, calls);
  assert.equal(countLines(calls, "tar ").length, 0, calls);
  assert.deepEqual(countLines(calls, "sleep "), ["sleep 5", "sleep 15", "sleep 30", "sleep 60"]);
  assert.match(run.stderr, /failed after 5 attempts/);
});

test("install does not retry a permanent release miss", () => {
  const { run, calls } = runInstall({
    curlFailures: 1,
    curlFailureStatus: 22,
    curlHttpCode: "404",
  });
  assert.notEqual(run.status, 0);
  assert.equal(countLines(calls, "curl ").length, 1, calls);
  assert.equal(countLines(calls, "tar ").length, 0, calls);
  assert.match(run.stderr, /not retryable/);
});

for (const code of ["408", "429", "502", "520", "599"]) {
  test(`install retries HTTP ${code}`, () => {
    const { run, calls } = runInstall({
      curlFailures: 1,
      curlFailureStatus: 22,
      curlHttpCode: code,
    });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(countLines(calls, "curl ").length, 2, calls);
    assert.deepEqual(countLines(calls, "counts "), ["counts curl=2 checksum=1 tar=1"]);
  });
}

test("install accepts the comma-separated coverage tool list", () => {
  const { directory, run, calls } = runInstall({
    tools: "cargo-llvm-cov@0.9.0,cargo-nextest@0.9.151",
  });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(countLines(calls, "curl ").length, 2, calls);
  assert.equal(countLines(calls, "tar ").length, 2, calls);
  assert.ok(fs.existsSync(path.join(directory, "cargo-tools/bin/cargo-llvm-cov")));
  assert.ok(fs.existsSync(path.join(directory, "cargo-tools/bin/cargo-nextest")));
});

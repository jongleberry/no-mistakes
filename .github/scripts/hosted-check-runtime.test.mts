import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createRequire } from "node:module";
import { parseTime } from "./hosted-check-metrics.mts";
import {
  CHECK_ARGS,
  TIMEOUT_ARGS,
  COLLECTION_DEADLINE_SECONDS,
  packageManifest,
  successful,
  reportedSample,
  leftoverCheckPids,
  terminateLeftoverCheckProcesses,
  LEFTOVER_KILL_GRACE_MS,
} from "./hosted-check-runtime.mts";
import { test } from "node:test";

test("keeps the consumer's exact default command and separate collection cap", () => {
  assert.deepEqual(CHECK_ARGS, [
    "exec",
    "no-mistakes",
    "--timeout",
    "0",
    "--lock-timeout",
    "0",
    "check",
  ]);
  assert.equal(COLLECTION_DEADLINE_SECONDS, 600);
  assert.deepEqual(TIMEOUT_ARGS, ["--foreground", "--signal=TERM", "--kill-after=5s"]);
  assert.equal(LEFTOVER_KILL_GRACE_MS, 5000);
});

test("kills leftover analyzers that timeout --foreground cannot reach", () => {
  // Prefix binaries, pnpm exec, the npm shim, and the harness itself must stay unmatched.
  const nativePath = "/tmp/fixture/node_modules/no-mistakes-linux-x64-gnu/bin/no-mistakes";
  const leftover = readFileSync(
    join(import.meta.dirname, "../../fixtures/hosted-check/leftover-processes.ps"),
    "utf8",
  );
  const clean = readFileSync(
    join(import.meta.dirname, "../../fixtures/hosted-check/leftover-processes-clean.ps"),
    "utf8",
  );
  const fixturePath = "/tmp/fixture";
  assert.deepEqual(leftoverCheckPids(leftover, nativePath, 4242, fixturePath), [77, 88]);
  assert.throws(() => leftoverCheckPids(leftover, "", 4242, fixturePath), /nativePath/);
  assert.throws(() => leftoverCheckPids(leftover, nativePath, 4242, ""), /fixturePath/);

  const signals = [];
  const sleeps = [];
  assert.deepEqual(
    terminateLeftoverCheckProcesses({
      psOutput: leftover,
      nativePath,
      fixturePath,
      selfPid: 4242,
      kill: (pid, signal) => {
        signals.push([pid, signal]);
        if (pid === 77 && signal === "SIGTERM") throw new Error("ESRCH");
        if (pid === 88 && signal === "SIGKILL") throw new Error("ESRCH");
      },
      sleep: (ms) => sleeps.push(ms),
    }),
    [77, 88],
  );
  assert.deepEqual(signals, [
    [77, "SIGTERM"],
    [88, "SIGTERM"],
    [77, "SIGKILL"],
    [88, "SIGKILL"],
  ]);
  assert.deepEqual(sleeps, [LEFTOVER_KILL_GRACE_MS]);
  assert.deepEqual(
    terminateLeftoverCheckProcesses({
      psOutput: clean,
      nativePath,
      fixturePath,
      kill: () => {
        throw new Error("should not kill");
      },
      sleep: () => {
        throw new Error("should not sleep");
      },
    }),
    [],
  );
});

test("finds the published manifest without requesting a private package export", () => {
  const manifest = join(
    import.meta.dirname,
    "../../fixtures/hosted-check/package-export/package.json",
  );
  const resolver = createRequire(manifest).resolve;
  assert.throws(() => resolver("hosted-check-fixture/package.json"), {
    code: "ERR_PACKAGE_PATH_NOT_EXPORTED",
  });
  assert.equal(packageManifest(resolver, "hosted-check-fixture"), manifest);
});

test("labels unreaped analyzer resources without changing deadline outcomes", () => {
  // The tiny counters belong to the killed launcher, not its busy analyzer.
  const raw = parseTime(
    readFileSync(
      join(import.meta.dirname, "../../fixtures/hosted-check/unreaped-analyzer.time"),
      "utf8",
    ),
  );
  for (const status of [
    { exit: 124 },
    { exit: 137 },
    { exit: 0, signal: "SIGTERM" },
    { exit: null },
  ]) {
    const measured = { ...raw, ...status };
    const reported = reportedSample(measured);
    assert.equal(
      reported.resourceStatus,
      status.exit === null ? "n/a (missing wrapper status)" : "n/a (killed)",
    );
    assert.equal(reported.user, null);
    assert.equal(reported.system, null);
    assert.equal(reported.rss_kib, null);
    assert.equal(reported.elapsed, raw.elapsed);
    assert.equal(successful(reported), successful(measured));
  }
  for (const exit of [0, 1]) {
    const completed = { ...raw, exit, elapsed: 100 };
    assert.equal(reportedSample(completed), completed);
  }
  assert.equal(raw.user, 0.05);
});

test("applies wrapper outcomes and the configured deadline to successful samples", () => {
  const sample = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/deadline.time"), "utf8"),
  );
  assert.equal(successful(sample), false);
  assert.equal(successful({ ...sample, deadlineSeconds: 180, elapsed: 180, exit: 0 }), false);
  assert.equal(successful({ ...sample, elapsed: 600, exit: 0 }), false);
  assert.equal(successful({ ...sample, deadlineSeconds: 180, elapsed: 179.99, exit: 0 }), true);
  assert.equal(successful({ ...sample, elapsed: 179, exit: 0, signal: "SIGTERM" }), false);
  assert.equal(successful({ ...sample, elapsed: 179, exit: 1 }), false);
});

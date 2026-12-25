import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { cpSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import {
  discard,
  isNativeCacheExtractor,
  listProcesses,
  parseUnixProcesses,
  parseWindowsProcesses,
  removeAbandonedArchives,
  stopExtractors,
} from "./native-cache-discard.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = join(import.meta.dirname, "../..");

test("both native workspace cache restore steps are non-fatal, bounded, and clean up incomplete restores", async (t) => {
  const { jobs } = readWorkflow(join(root, ".github/workflows/ci.yml"));
  for (const jobName of ["native-api-tests", "native-api-tests-macos"]) {
    await t.test(jobName, () => {
      const steps = jobs[jobName].steps;
      const restoreIndex = steps.findIndex((step) => step.id === "native-workspace-cache");
      assert.ok(restoreIndex >= 0, `${jobName}: missing native-workspace-cache step`);

      const restore = steps[restoreIndex];
      assert.match(restore.uses, /^actions\/cache\/restore@[a-f0-9]{40}$/, jobName);
      assert.equal(
        restore["continue-on-error"],
        true,
        `${jobName}: cache restore timeout or failure must not fail the job`,
      );
      assert.equal(
        restore["timeout-minutes"],
        3,
        `${jobName}: cache restore must stay bounded to 3 minutes`,
      );

      const cleanup = steps[restoreIndex + 1];
      assert.ok(cleanup, `${jobName}: missing cleanup step after native-workspace-cache`);
      assert.equal(cleanup.name, "Discard incomplete native cache restore", jobName);
      assert.equal(cleanup.run, "node .github/scripts/native-cache-discard.mts", jobName);
      assert.equal(cleanup["timeout-minutes"], 2, jobName);
      assert.deepEqual(
        cleanup.env,
        { CACHE_RESTORE_OUTCOME: "${{ steps.native-workspace-cache.outcome }}" },
        jobName,
      );
      assert.equal(
        cleanup.if.replace(/\s+/g, " ").trim(),
        "${{ !cancelled() && steps.native-workspace-cache.outcome != 'skipped' && (steps.native-workspace-cache.outcome != 'success' || !steps.native-workspace-cache.outputs.cache-matched-key) }}",
        jobName,
      );

      const build = steps.find((step) => step.name === "Build native CLI and N-API addon");
      assert.ok(build, `${jobName}: missing Build native CLI and N-API addon step`);
      assert.ok(
        steps.indexOf(cleanup) < steps.indexOf(build),
        `${jobName}: incomplete cache must be discarded before building`,
      );
      assert.equal(
        build.if,
        "${{ steps.build-artifact-source.outputs.reuse != 'true' }}",
        `${jobName}: build must still run cold when cache restore fails or times out`,
      );
      assert.match(
        build.env.NATIVE_RUST_CACHE_HIT,
        /steps\.native-workspace-cache\.outputs\.cache-hit == 'true'/,
        jobName,
      );
    });
  }
});

test("native cache extractor matcher accepts macOS, Windows, and Linux tar invocations and rejects unrelated work", () => {
  const macWorkspace = "/Users/runner/work/no-mistakes/no-mistakes";
  const macTemp = "/Users/runner/work/_temp";
  assert.equal(
    isNativeCacheExtractor(
      "/opt/homebrew/bin/gtar -xf /Users/runner/work/_temp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -P -C /Users/runner/work/no-mistakes/no-mistakes --delay-directory-restore --use-compress-program unzstd",
      macWorkspace,
      macTemp,
    ),
    true,
  );

  const winWorkspace = "D:\\a\\no-mistakes\\no-mistakes";
  const winTemp = "D:\\a\\_temp";
  assert.equal(
    isNativeCacheExtractor(
      '"C:\\Program Files\\Git\\usr\\bin\\tar.exe" -xf D:/a/_temp/b04e8755-4b63-4cc1-8f3e-3b15a12258b9/cache.tzst -P -C D:/a/no-mistakes/no-mistakes --force-local --use-compress-program "zstd -d"',
      winWorkspace,
      winTemp,
    ),
    true,
  );
  assert.equal(
    isNativeCacheExtractor(
      '"C:\\Program Files\\Git\\usr\\bin\\tar.exe" -x -f "D:\\a\\_temp\\b04e8755-4b63-4cc1-8f3e-3b15a12258b9\\cache.tar.gz" -P -C "D:\\a\\no-mistakes\\no-mistakes"',
      winWorkspace,
      winTemp,
    ),
    true,
  );

  // Reject archive creation, wrong temp dir, prefix-matched workspace, non-tar command, malformed quotes, or missing args.
  assert.equal(
    isNativeCacheExtractor(
      "/opt/homebrew/bin/gtar -cf /Users/runner/work/_temp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -P -C /Users/runner/work/no-mistakes/no-mistakes",
      macWorkspace,
      macTemp,
    ),
    false,
  );
  assert.equal(
    isNativeCacheExtractor(
      "/opt/homebrew/bin/gtar -xf /tmp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -P -C /Users/runner/work/no-mistakes/no-mistakes",
      macWorkspace,
      macTemp,
    ),
    false,
  );
  assert.equal(
    isNativeCacheExtractor(
      "/opt/homebrew/bin/gtar -xf /Users/runner/work/_temp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -P -C /Users/runner/work/no-mistakes/no-mistakes-other",
      macWorkspace,
      macTemp,
    ),
    false,
  );
  assert.equal(
    isNativeCacheExtractor(
      "bash -c '/opt/homebrew/bin/gtar -xf /Users/runner/work/_temp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -C /Users/runner/work/no-mistakes/no-mistakes'",
      macWorkspace,
      macTemp,
    ),
    false,
  );
  assert.equal(isNativeCacheExtractor('"unclosed', macWorkspace, macTemp), false);
  assert.equal(isNativeCacheExtractor("   ", macWorkspace, macTemp), false);
  assert.equal(isNativeCacheExtractor(null, macWorkspace, macTemp), false);
  assert.equal(isNativeCacheExtractor("/usr/bin/tar -xf a -C b", "/", "/"), false);
});

test("process parsers and platform adapters handle Unix and Windows outputs and errors", async () => {
  assert.deepEqual(parseUnixProcesses("  123 /opt/homebrew/bin/gtar -xf a\nnot-a-pid foo\n"), [
    { pid: 123, commandLine: "/opt/homebrew/bin/gtar -xf a" },
  ]);
  assert.deepEqual(parseWindowsProcesses(""), []);
  assert.deepEqual(
    parseWindowsProcesses(JSON.stringify({ ProcessId: 42, CommandLine: "tar.exe -xf a" })),
    [{ pid: 42, commandLine: "tar.exe -xf a" }],
  );
  assert.deepEqual(
    parseWindowsProcesses(
      JSON.stringify([
        { ProcessId: 42, CommandLine: "tar.exe -xf a" },
        { ProcessId: 43, CommandLine: null },
      ]),
    ),
    [{ pid: 42, commandLine: "tar.exe -xf a" }],
  );

  assert.throws(
    () =>
      listProcesses({
        platform: "darwin",
        spawnSync: () => ({ status: 1, stderr: "ps failed" }),
      }),
    /Unable to inspect Unix processes/,
  );
  assert.throws(
    () =>
      listProcesses({
        platform: "win32",
        spawnSync: () => ({ status: null, error: new Error("missing powershell") }),
      }),
    /Unable to inspect Windows processes/,
  );

  // Transient scan failures are retried without dropping tracked PIDs; persistent failures abort discard before deleting files.
  const unixCmd =
    "/opt/homebrew/bin/gtar -xf /Users/runner/work/_temp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -P -C /Users/runner/work/no-mistakes/no-mistakes";
  let retryScans = 0;
  let retryKilled = [];
  const retryStopped = await stopExtractors(
    "/Users/runner/work/no-mistakes/no-mistakes",
    "/Users/runner/work/_temp",
    {
      platform: "darwin",
      selfPid: 1,
      timeoutMs: 1000,
      pollMs: 1,
      delay: async () => {},
      log: () => {},
      kill: (pid) => retryKilled.push(pid),
      spawnSync: () => {
        retryScans += 1;
        if (retryScans === 1) return { status: 1, stderr: "transient initial ps failure" };
        if (retryScans === 2) return { status: 0, stdout: ` 888 ${unixCmd}\n` };
        if (retryScans === 3) return { status: 1, stderr: "transient exit-poll ps failure" };
        return { status: 0, stdout: "" };
      },
    },
  );
  assert.deepEqual(retryStopped, [888]);
  assert.deepEqual(retryKilled, [888]);

  let failTicks = 0;
  let rmCalled = false;
  await assert.rejects(
    discard(
      {
        GITHUB_WORKSPACE: "/Users/runner/work/no-mistakes/no-mistakes",
        RUNNER_TEMP: "/Users/runner/work/_temp",
      },
      {
        platform: "darwin",
        timeoutMs: 100,
        pollMs: 1,
        now: () => {
          failTicks += 60;
          return failTicks;
        },
        delay: async () => {},
        rmSync: () => {
          rmCalled = true;
        },
        spawnSync: () => ({ status: 1, stderr: "persistent ps failure" }),
      },
    ),
    /Unable to inspect Unix processes/,
  );
  assert.equal(rmCalled, false, "discard must not delete paths when process inspection fails");

  // Simulated Windows extractor termination with taskkill and exit wait.
  const winCmd =
    '"C:\\Program Files\\Git\\usr\\bin\\tar.exe" -xf D:/a/_temp/b04e8755-4b63-4cc1-8f3e-3b15a12258b9/cache.tzst -P -C D:/a/no-mistakes/no-mistakes --force-local';
  const calls = [];
  let scans = 0;
  const logs = [];
  const stopped = await stopExtractors("D:\\a\\no-mistakes\\no-mistakes", "D:\\a\\_temp", {
    platform: "win32",
    selfPid: 1,
    delay: async () => {},
    log: (msg) => logs.push(msg),
    spawnSync: (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "taskkill") return { status: 0, stdout: "" };
      scans += 1;
      return {
        status: 0,
        stdout: scans < 3 ? JSON.stringify([{ ProcessId: 900, CommandLine: winCmd }]) : "[]",
      };
    },
  });
  assert.deepEqual(stopped, [900]);
  assert.ok(calls.some(([cmd, args]) => cmd === "taskkill" && args.includes("900")));
  assert.match(logs[0], /PID 900/);

  // Unix ESRCH is ignored; non-ESRCH rethrows; stuck extractor times out with PID list.
  let unixScans = 0;
  await stopExtractors("/Users/runner/work/no-mistakes/no-mistakes", "/Users/runner/work/_temp", {
    platform: "darwin",
    selfPid: 1,
    delay: async () => {},
    log: () => {},
    kill: () => {
      const err = new Error("gone");
      err.code = "ESRCH";
      throw err;
    },
    spawnSync: () => {
      unixScans += 1;
      return { status: 0, stdout: unixScans === 1 ? ` 777 ${unixCmd}\n` : "" };
    },
  });

  await assert.rejects(
    stopExtractors("/Users/runner/work/no-mistakes/no-mistakes", "/Users/runner/work/_temp", {
      platform: "darwin",
      selfPid: 1,
      kill: () => {
        const err = new Error("denied");
        err.code = "EPERM";
        throw err;
      },
      spawnSync: () => ({ status: 0, stdout: ` 777 ${unixCmd}\n` }),
    }),
    /denied/,
  );

  let ticks = 0;
  await assert.rejects(
    stopExtractors("/Users/runner/work/no-mistakes/no-mistakes", "/Users/runner/work/_temp", {
      platform: "darwin",
      selfPid: 1,
      timeoutMs: 100,
      pollMs: 1,
      now: () => {
        ticks += 60;
        return ticks;
      },
      delay: async () => {},
      kill: () => {},
      spawnSync: () => ({ status: 0, stdout: ` 777 ${unixCmd}\n` }),
    }),
    /Native cache extractors still running: 777/,
  );

  await assert.rejects(discard({}), /GITHUB_WORKSPACE and RUNNER_TEMP/);
});

test("Windows process listing retries after a slow timed-out call and fails when every call times out", async () => {
  const winWorkspace = "D:\\a\\no-mistakes\\no-mistakes";
  const winTemp = "D:\\a\\_temp";
  const winCmd =
    '"C:\\Program Files\\Git\\usr\\bin\\tar.exe" -xf D:/a/_temp/b04e8755-4b63-4cc1-8f3e-3b15a12258b9/cache.tzst -P -C D:/a/no-mistakes/no-mistakes --force-local';
  const timeoutResult = () => ({
    status: null,
    error: Object.assign(new Error("spawnSync powershell ETIMEDOUT"), { code: "ETIMEDOUT" }),
  });

  // Case 1: first call times out, second succeeds with no extractors.
  let elapsed = 0;
  let attempts = 0;
  const stoppedEmpty = await stopExtractors(winWorkspace, winTemp, {
    platform: "win32",
    selfPid: 1,
    now: () => elapsed,
    delay: async (ms) => {
      elapsed += ms;
    },
    log: () => {},
    spawnSync: (_cmd, _args, spawnOptions) => {
      attempts += 1;
      if (attempts === 1) {
        elapsed += spawnOptions.timeout + 500;
        return timeoutResult();
      }
      return { status: 0, stdout: "[]" };
    },
  });
  assert.deepEqual(stoppedEmpty, []);
  assert.equal(attempts, 2);

  // Case 2: first call times out, second finds a running Windows tar.exe extractor, taskkill stops it, third sees [].
  elapsed = 0;
  attempts = 0;
  const taskkillCalls = [];
  const stoppedRunning = await stopExtractors(winWorkspace, winTemp, {
    platform: "win32",
    selfPid: 1,
    now: () => elapsed,
    delay: async (ms) => {
      elapsed += ms;
    },
    log: () => {},
    spawnSync: (cmd, args, spawnOptions) => {
      if (cmd === "taskkill") {
        taskkillCalls.push(args);
        return { status: 0, stdout: "" };
      }
      attempts += 1;
      if (attempts === 1) {
        elapsed += spawnOptions.timeout + 500;
        return timeoutResult();
      }
      return {
        status: 0,
        stdout: attempts === 2 ? JSON.stringify([{ ProcessId: 900, CommandLine: winCmd }]) : "[]",
      };
    },
  });
  assert.deepEqual(stoppedRunning, [900]);
  assert.ok(taskkillCalls.some((args) => args.includes("900")));

  // Case 3: every call times out inside discard with failed restore; retries within default budget and deletes nothing.
  elapsed = 0;
  attempts = 0;
  let removed = false;
  await assert.rejects(
    discard(
      {
        GITHUB_WORKSPACE: winWorkspace,
        RUNNER_TEMP: winTemp,
        CACHE_RESTORE_OUTCOME: "failure",
      },
      {
        platform: "win32",
        now: () => elapsed,
        delay: async (ms) => {
          elapsed += ms;
        },
        rmSync: () => {
          removed = true;
        },
        spawnSync: (_cmd, _args, spawnOptions) => {
          attempts += 1;
          elapsed += spawnOptions.timeout + 500;
          return timeoutResult();
        },
      },
    ),
    /Unable to inspect Windows processes before cache cleanup: spawnSync powershell ETIMEDOUT/,
  );
  assert.equal(attempts, 3);
  assert.equal(removed, false, "discard must not delete paths when Windows process listing fails");
});

test("discard skips process listing on a clean cache miss without abandoned archives, and still inspects when an archive remains or restore failed", async () => {
  const workspace = "/Users/runner/work/no-mistakes/no-mistakes";
  const runnerTemp = "/Users/runner/work/_temp";
  const archiveUuid = "e37862c8-13b3-4b86-9a69-c49577f5dbd0";
  const archiveDir = join(runnerTemp, archiveUuid);
  const winCmd =
    '"C:\\Program Files\\Git\\usr\\bin\\tar.exe" -xf /Users/runner/work/_temp/e37862c8-13b3-4b86-9a69-c49577f5dbd0/cache.tzst -P -C /Users/runner/work/no-mistakes/no-mistakes';
  const dirent = (name, isDir) => ({
    name,
    isDirectory: () => isDir,
    isFile: () => !isDir,
  });

  // Case 1: clean miss (outcome=success) with no abandoned archives skips process listing but still wipes target paths.
  let spawnCalls = 0;
  const removedPaths = [];
  await discard(
    {
      GITHUB_WORKSPACE: workspace,
      RUNNER_TEMP: runnerTemp,
      CACHE_RESTORE_OUTCOME: "success",
    },
    {
      platform: "win32",
      existsSync: () => false,
      rmSync: (targetPath) => removedPaths.push(targetPath),
      spawnSync: () => {
        spawnCalls += 1;
        return { status: 0, stdout: "[]" };
      },
    },
  );
  assert.equal(spawnCalls, 0);
  assert.deepEqual(removedPaths, [
    join(workspace, "target", "debug"),
    join(workspace, "target", ".rustc_info.json"),
    join(runnerTemp, "nm-cargo-inputs"),
  ]);

  // Case 2a: outcome=success with an abandoned archive still stops a running extractor before removing paths.
  const events = [];
  let scans = 0;
  await discard(
    {
      GITHUB_WORKSPACE: workspace,
      RUNNER_TEMP: runnerTemp,
      CACHE_RESTORE_OUTCOME: "success",
    },
    {
      platform: "win32",
      selfPid: 1,
      existsSync: () => true,
      readdirSync: (dir) => {
        if (dir === runnerTemp) return [dirent(archiveUuid, true)];
        if (dir === archiveDir) return [dirent("cache.tzst", false)];
        return [];
      },
      delay: async () => {},
      log: () => {},
      rmSync: (targetPath) => events.push(`rm:${targetPath}`),
      spawnSync: (cmd, args) => {
        if (cmd === "taskkill") {
          events.push(`taskkill:${args.join(" ")}`);
          return { status: 0, stdout: "" };
        }
        scans += 1;
        events.push(`scan:${scans}`);
        return {
          status: 0,
          stdout: scans === 1 ? JSON.stringify([{ ProcessId: 901, CommandLine: winCmd }]) : "[]",
        };
      },
    },
  );
  assert.ok(scans >= 1);
  const killIdx = events.findIndex((entry) => entry.startsWith("taskkill:") && entry.includes("901"));
  const firstRmIdx = events.findIndex((entry) => entry.startsWith("rm:"));
  assert.ok(killIdx >= 0 && firstRmIdx > killIdx, "extractor must be stopped before deleting files");

  // Case 2b: outcome=success with an abandoned archive rejects without removing paths if process listing fails persistently.
  let failTicks = 0;
  let failedCalls = 0;
  let removedOnFailure = false;
  await assert.rejects(
    discard(
      {
        GITHUB_WORKSPACE: workspace,
        RUNNER_TEMP: runnerTemp,
        CACHE_RESTORE_OUTCOME: "success",
      },
      {
        platform: "win32",
        existsSync: () => true,
        readdirSync: (dir) => {
          if (dir === runnerTemp) return [dirent(archiveUuid, true)];
          if (dir === archiveDir) return [dirent("cache.tzst", false)];
          return [];
        },
        now: () => failTicks,
        delay: async (ms) => {
          failTicks += ms;
        },
        rmSync: () => {
          removedOnFailure = true;
        },
        spawnSync: (_cmd, _args, spawnOptions) => {
          failedCalls += 1;
          failTicks += spawnOptions.timeout + 500;
          return {
            status: null,
            error: Object.assign(new Error("spawnSync powershell ETIMEDOUT"), {
              code: "ETIMEDOUT",
            }),
          };
        },
      },
    ),
    /Unable to inspect Windows processes before cache cleanup/,
  );
  assert.ok(failedCalls >= 1);
  assert.equal(removedOnFailure, false);

  // Case 3: outcome=failure with no abandoned archives still inspects processes.
  let failureOutcomeCalls = 0;
  await discard(
    {
      GITHUB_WORKSPACE: workspace,
      RUNNER_TEMP: runnerTemp,
      CACHE_RESTORE_OUTCOME: "failure",
    },
    {
      platform: "win32",
      existsSync: () => false,
      rmSync: () => {},
      spawnSync: () => {
        failureOutcomeCalls += 1;
        return { status: 0, stdout: "[]" };
      },
    },
  );
  assert.ok(failureOutcomeCalls >= 1);
});

test(
  "discard stops a live native cache extractor and removes partial target and sidecar state",
  { skip: process.platform === "win32", timeout: 5000 },
  async () => {
    const scratch = mkdtempSync(join(tmpdir(), "native-cache-discard-"));
    const runnerTemp = join(scratch, "runner temp");
    const workspace = join(scratch, "workspace");
    const target = join(workspace, "target");
    const sidecar = join(runnerTemp, "nm-cargo-inputs");
    const folder = join(runnerTemp, "e37862c8-13b3-4b86-9a69-c49577f5dbd0");
    const archive = join(folder, "cache.tzst");
    const unrelatedFile = join(runnerTemp, "11111111-1111-1111-1111-111111111111", "keep.txt");
    const mixedArchive = join(runnerTemp, "22222222-2222-2222-2222-222222222222", "cache.tar.gz");
    const mixedKeep = join(runnerTemp, "22222222-2222-2222-2222-222222222222", "other.txt");
    const command = join(import.meta.dirname, "native-cache-discard.mts");
    const fixtureRoot = join(root, "fixtures/ci-native-cache/discard");
    let child;
    try {
      cpSync(join(fixtureRoot, "runner-temp"), runnerTemp, { recursive: true });
      cpSync(join(fixtureRoot, "workspace"), workspace, { recursive: true });
      child = spawn("bash", [
        "-c",
        'exec -a /opt/homebrew/bin/gtar bash "$@"',
        "extractor",
        "-xf",
        archive,
        "-P",
        "-C",
        workspace,
        "--delay-directory-restore",
        "--use-compress-program",
        "unzstd",
      ]);
      const exited = once(child, "exit");
      const [ready] = await once(child.stdout, "data");
      assert.match(ready.toString(), /ready/);

      const result = spawnSync(process.execPath, [command], {
        env: {
          ...process.env,
          GITHUB_WORKSPACE: workspace,
          RUNNER_TEMP: runnerTemp,
        },
        encoding: "utf8",
      });
      assert.equal(result.status, 0, result.stderr);
      assert.match(result.stdout, /Stopped unfinished native cache extraction/);
      assert.equal(existsSync(join(target, "debug")), false);
      assert.equal(existsSync(join(target, ".rustc_info.json")), false);
      assert.equal(existsSync(sidecar), false);
      assert.equal(existsSync(archive), false);
      assert.equal(existsSync(folder), false);
      assert.equal(existsSync(unrelatedFile), true);
      assert.equal(existsSync(mixedArchive), false);
      assert.equal(existsSync(mixedKeep), true);
      removeAbandonedArchives(join(scratch, "missing-runner-temp"));
      assert.deepEqual(await exited, [null, "SIGKILL"]);
    } finally {
      child?.kill("SIGKILL");
      rmSync(scratch, { recursive: true, force: true });
    }
  },
);

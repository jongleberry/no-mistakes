const assert = require("node:assert/strict");
const { spawn, spawnSync } = require("node:child_process");
const { once } = require("node:events");
const { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { test } = require("node:test");
const {
  discard,
  isNativeCacheExtractor,
  listProcesses,
  parseUnixProcesses,
  parseWindowsProcesses,
  removeAbandonedArchives,
  stopExtractors,
} = require("./native-cache-discard.cjs");
const { readWorkflow } = require("./workflow-contract.cjs");

const root = join(__dirname, "../..");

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
      assert.equal(cleanup.run, "node .github/scripts/native-cache-discard.cjs", jobName);
      assert.equal(cleanup["timeout-minutes"], 2, jobName);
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
    const unrelatedDir = join(runnerTemp, "11111111-1111-1111-1111-111111111111");
    const unrelatedFile = join(unrelatedDir, "keep.txt");
    const mixedDir = join(runnerTemp, "22222222-2222-2222-2222-222222222222");
    const mixedArchive = join(mixedDir, "cache.tar.gz");
    const mixedKeep = join(mixedDir, "other.txt");
    const command = join(__dirname, "native-cache-discard.cjs");
    let child;
    try {
      mkdirSync(folder, { recursive: true });
      mkdirSync(sidecar, { recursive: true });
      mkdirSync(unrelatedDir, { recursive: true });
      mkdirSync(mixedDir, { recursive: true });
      cpSync(join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"), archive);
      cpSync(join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"), unrelatedFile);
      cpSync(join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"), mixedArchive);
      cpSync(join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"), mixedKeep);
      cpSync(join(root, "fixtures/rust-drop-test-executables/legacy/target"), target, {
        recursive: true,
      });
      cpSync(
        join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"),
        join(target, ".rustc_info.json"),
      );
      cpSync(
        join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"),
        join(sidecar, "cargo-cache-inputs.json"),
      );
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

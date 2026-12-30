const assert = require("node:assert/strict");
const { mkdtemp, mkdir, readFile, rm, writeFile } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const {
  boundedDiagnostic,
  main,
  parsePlanningImpactArgs,
  runPlanningImpact,
} = require("../planning-impact-cli");
const {
  firstSubcommand,
  launchNative,
  main: launcherMain,
  planningImpactArgs,
  runIfMain,
} = require("../bin/no-mistakes.js");

test("parses the planning-impact artifact command and its invocation controls", () => {
  assert.deepEqual(
    parsePlanningImpactArgs(
      [
        "--changed-files",
        "changed.txt",
        "--output-dir=output",
        "--broad",
        "--timeout",
        "0",
        "--lock-timeout",
        "12",
        "--fail-on-lock",
        "-j",
        "2",
        "--profile",
        "ci",
      ],
      "/repo",
    ),
    {
      root: "/repo",
      changedFilesManifest: "changed.txt",
      outputDirectory: "output",
      broad: true,
      timeout: 0,
      lockTimeout: 12,
      failOnLock: true,
      jobs: 2,
      profile: "ci",
    },
  );
});

test("reports help and rejects missing or unknown planning-impact arguments", () => {
  assert.equal(parsePlanningImpactArgs(["--help"], "/repo"), null);
  assert.throws(
    () => parsePlanningImpactArgs(["--changed-files", "changed.txt"], "/repo"),
    /usage: no-mistakes planning-impact/,
  );
  assert.throws(
    () => parsePlanningImpactArgs(["--changed-files", "x", "--output-dir", "y", "--wat"], "/repo"),
    /Unknown option/,
  );
  assert.throws(
    () =>
      parsePlanningImpactArgs(["--changed-files", "x", "--output-dir", "y", "--jobs=-1"], "/repo"),
    /jobs must be a non-negative integer/,
  );
  assert.throws(
    () =>
      parsePlanningImpactArgs(
        ["--changed-files", "x", "--output-dir", "y", "--timeout=9007199254740992"],
        "/repo",
      ),
    /timeout must be a safe integer/,
  );
  assert.throws(
    () =>
      parsePlanningImpactArgs(
        ["--changed-files", "x", "--output-dir", "y", "--profile", "dev"],
        "/repo",
      ),
    /profile must be "ci"/,
  );
  assert.throws(
    () =>
      parsePlanningImpactArgs(["--changed-files", "x", "--output-dir", "y", "unexpected"], "/repo"),
    /Unexpected argument/,
  );
});

test("planning-impact without a manifest prints usage before writing artifacts", async () => {
  const fixture = join(__dirname, "../../../fixtures/napi/launcher/missing-manifest.json");
  const argv = JSON.parse(await readFile(fixture, "utf8"));
  let stderr = "";
  const io = { stderr: { write: (text) => (stderr += text) } };
  await launcherMain(argv, {
    io,
    runPlanning: (args) => main(args, "/repo", io, () => assert.fail("unexpected write")),
  });
  assert.equal(io.exitCode, 1);
  assert.match(stderr, /^Error: usage: no-mistakes planning-impact --changed-files <manifest>/);
});

test("does not call the writer for help and renders no success output", async () => {
  let calls = 0;
  assert.equal(
    await runPlanningImpact(["--help"], "/repo", async () => {
      calls += 1;
    }),
    null,
  );
  assert.equal(calls, 0);
  let stdout = "";
  await main(
    ["--changed-files", "changed.txt", "--output-dir", "output"],
    "/repo",
    { stdout: { write: (value) => (stdout += value) } },
    async () => {},
  );
  assert.equal(stdout, "");
  assert.equal(boundedDiagnostic("failure"), "failure\n");
});

test("loads the planning writer lazily when main receives no writer", async () => {
  const planningPath = require.resolve("../planning");
  const previous = require.cache[planningPath];
  const calls = [];
  require.cache[planningPath] = {
    exports: { createArtifactWriter: () => async (options) => calls.push(options) },
  };
  try {
    await main(["--changed-files", "changed.txt", "--output-dir", "output"], "/repo", {
      stdout: { write() {} },
    });
    assert.deepEqual(calls, [
      {
        root: "/repo",
        changedFilesManifest: "changed.txt",
        outputDirectory: "output",
        broad: false,
      },
    ]);
  } finally {
    if (previous) require.cache[planningPath] = previous;
    else delete require.cache[planningPath];
  }
});

test("translates invocation.lock wait guidance in the CLI analysis callback", async () => {
  const planningPath = require.resolve("../planning");
  const indexPath = require.resolve("../index");
  const previousPlanning = require.cache[planningPath];
  const previousIndex = require.cache[indexPath];
  let analyze;
  let handler;
  const received = [];
  require.cache[planningPath] = {
    exports: {
      createArtifactWriter: (analyzeFn) => {
        analyze = analyzeFn;
        return async () => {};
      },
    },
  };
  require.cache[indexPath] = {
    exports: {
      analyzeProject: async (request) => {
        received.push(request);
        return handler(request);
      },
    },
  };
  try {
    await main(["--changed-files", "changed.txt", "--output-dir", "output"], "/repo", {
      stdout: { write() {} },
    });
    const ok = { reports: [] };
    handler = async () => ok;
    assert.equal(await analyze({ root: "/repo" }), ok);
    assert.deepEqual(received, [{ root: "/repo" }]);

    const failure = (message, details) => {
      const error = new Error(message);
      if (details) error.details = details;
      return error;
    };

    handler = async () => {
      throw failure(
        "timed out after 1 seconds waiting for another no-mistakes invocation. Set lockTimeout in seconds to control this wait (0 waits indefinitely). timeout in seconds limits the command itself.",
        { phase: "invocation.lock", kind: "lock_timeout" },
      );
    };
    await assert.rejects(analyze({ root: "/repo" }), {
      message:
        "timed out after 1 seconds waiting for another no-mistakes invocation; control this wait with --lock-timeout (0 waits indefinitely; --timeout limits the command itself)",
    });

    handler = async () => {
      throw failure(
        "invocation budget of 100 milliseconds expired while waiting for another no-mistakes run to release the lock. No analysis started. Try again later or increase invocationTimeoutMs (milliseconds).",
        { phase: "invocation.lock", kind: "deadline" },
      );
    };
    await assert.rejects(analyze({ root: "/repo" }), {
      message:
        "invocation budget of 100 milliseconds expired while waiting for another no-mistakes run to release the lock. No analysis started. Try again later or increase --invocation-timeout-ms.",
    });

    for (const [message, details] of [
      [
        "another no-mistakes invocation is already running",
        { phase: "invocation.lock", kind: "lock_busy" },
      ],
      ["command timed out after 5 seconds during check", { phase: "check", kind: "deadline" }],
      ["plain analysis failure", undefined],
    ]) {
      handler = async () => {
        throw failure(message, details);
      };
      await assert.rejects(analyze({ root: "/repo" }), { message });
    }
  } finally {
    if (previousPlanning) require.cache[planningPath] = previousPlanning;
    else delete require.cache[planningPath];
    if (previousIndex) require.cache[indexPath] = previousIndex;
    else delete require.cache[indexPath];
  }
});

test("runs the public writer with cwd as root", async () => {
  const calls = [];
  await runPlanningImpact(
    ["--changed-files", "changed.txt", "--output-dir", "output", "--broad"],
    "/repo",
    async (options) => calls.push(options),
  );
  assert.deepEqual(calls, [
    {
      root: "/repo",
      changedFilesManifest: "changed.txt",
      outputDirectory: "output",
      broad: true,
    },
  ]);
});

test("prints help before loading the native addon", async () => {
  let stdout = "";
  await main(["--help"], "/repo", { stdout: { write: (value) => (stdout += value) } });
  assert.match(stdout, /usage: no-mistakes planning-impact/);
});

test("bounds CLI diagnostics without splitting UTF-8 characters", () => {
  const detail = "é".repeat(4_096);
  assert.ok(Buffer.byteLength(boundedDiagnostic(new Error(detail))) <= 4_096);
  assert.equal(boundedDiagnostic(new Error(detail)).includes("\ufffd"), false);
});

test("runs the CLI entry only when the module is executed directly", () => {
  let started = false;
  runIfMain(module, module, () => {
    started = true;
  });
  assert.equal(started, true);
  runIfMain({}, module, () => {
    started = false;
  });
  assert.equal(started, true);
});

test("forwards a positive millisecond invocation budget without mistaking it for a command", () => {
  const args = [
    "--changed-files",
    "changed.txt",
    "--output-dir",
    "output",
    "--invocation-timeout-ms",
    "3500",
  ];
  assert.equal(parsePlanningImpactArgs(args, "/repo").invocationTimeoutMs, 3500);
  assert.equal(
    firstSubcommand(["--invocation-timeout-ms", "3500", "planning-impact"]),
    "planning-impact",
  );
  assert.equal(
    firstSubcommand(["--invocation-timeout-ms=3500", "planning-impact"]),
    "planning-impact",
  );
  for (const value of ["0", "-1", "1.5", "Infinity", "9007199254740992"]) {
    assert.throws(
      () => parsePlanningImpactArgs([...args.slice(0, -1), value], "/repo"),
      /invocation-timeout-ms/,
    );
  }
});

test("recognizes planning-impact only as the first actual subcommand", () => {
  assert.equal(firstSubcommand(["--timeout", "5", "planning-impact"]), "planning-impact");
  assert.equal(firstSubcommand(["--jobs=2", "planning-impact"]), "planning-impact");
  assert.equal(firstSubcommand(["--fail-on-lock", "planning-impact"]), "planning-impact");
  assert.equal(firstSubcommand(["--", "planning-impact"]), undefined);
  assert.equal(firstSubcommand([]), undefined);
  assert.equal(firstSubcommand(["--timings", "planning-impact"]), "--timings");
  assert.equal(firstSubcommand(["--wat", "planning-impact"]), "--wat");
  assert.equal(firstSubcommand(["dependencies", "planning-impact"]), "dependencies");
  assert.deepEqual(
    planningImpactArgs([
      "--timeout",
      "5",
      "planning-impact",
      "--changed-files",
      "x",
      "--output-dir",
      "y",
    ]),
    ["--timeout", "5", "--changed-files", "x", "--output-dir", "y"],
  );
});

test("forwards a successful planning command and native command unchanged", async () => {
  const planningCalls = [];
  await launcherMain(["--profile", "ci", "planning-impact", "--help"], {
    runPlanning: async (args) => planningCalls.push(args),
  });
  assert.deepEqual(planningCalls, [["--profile", "ci", "--help"]]);
  const nativeCalls = [];
  await launcherMain(["dependencies", "src/a.ts"], {
    launchNativeFn: (args) => nativeCalls.push(args),
  });
  await launcherMain(["--", "planning-impact"], {
    launchNativeFn: (args) => nativeCalls.push(args),
  });
  assert.deepEqual(nativeCalls, [
    ["dependencies", "src/a.ts"],
    ["--", "planning-impact"],
  ]);
});

test("runs the default planning command through the launcher", async () => {
  let stdout = "";
  await launcherMain(["planning-impact", "--help"], {
    io: { stdout: { write: (value) => (stdout += value) } },
  });
  assert.match(stdout, /usage: no-mistakes planning-impact/);
});

test("bounds a rejected planning command at the launcher boundary", async () => {
  let stderr = "";
  const io = { exitCode: undefined, stderr: { write: (value) => (stderr += value) } };
  await launcherMain(["planning-impact"], {
    io,
    runPlanning: async () => {
      throw new Error("é".repeat(4_096));
    },
  });
  assert.equal(io.exitCode, 1);
  assert.ok(Buffer.byteLength(stderr) <= 4_096);
  assert.equal(stderr.includes("\ufffd"), false);
});

test("delegates native arguments unchanged and propagates its exit code", async () => {
  const calls = [];
  const handlers = {};
  const child = { on: (event, handler) => (handlers[event] = handler) };
  const io = { exitCode: undefined };
  launchNative(
    ["--timeout", "5", "dependencies", "src/a.ts"],
    (file, argv, options) => {
      calls.push({ file, argv, options });
      return child;
    },
    io,
    process.kill,
    () => ({ cliPath: "/native/no-mistakes" }),
  );
  handlers.exit(23, null);
  assert.deepEqual(calls[0].argv, ["--timeout", "5", "dependencies", "src/a.ts"]);
  assert.equal(io.exitCode, 23);
});

test("reports native spawn errors and preserves signal or null-code exits", () => {
  const handlers = {};
  const io = { exitCode: undefined, stderr: { write: (value) => (io.error = value) } };
  launchNative(
    [],
    () => ({ on: (event, handler) => (handlers[event] = handler) }),
    io,
    process.kill,
    () => ({ cliPath: "/native/no-mistakes" }),
  );
  handlers.error(new Error("spawn failed"));
  assert.equal(io.exitCode, 1);
  assert.equal(io.error, "spawn failed\n");
  handlers.error("spawn failed");
  assert.equal(io.error, "spawn failed\n");
  handlers.exit(null, null);
  assert.equal(io.exitCode, 1);

  const signalHandlers = {};
  const signals = [];
  launchNative(
    [],
    () => ({ on: (event, handler) => (signalHandlers[event] = handler) }),
    { stderr: { write() {} } },
    (pid, signal) => signals.push({ pid, signal }),
    () => ({ cliPath: "/native/no-mistakes" }),
  );
  signalHandlers.exit(null, "SIGTERM");
  assert.deepEqual(signals, [{ pid: process.pid, signal: "SIGTERM" }]);
});

test("reports a selected-platform resolver failure before attempting to spawn", () => {
  const io = { exitCode: undefined, stderr: { write: (value) => (io.error = value) } };
  const result = launchNative(
    ["dependencies", "src/a.ts"],
    () => assert.fail("the CLI must not spawn without its matching platform package"),
    io,
    process.kill,
    () => {
      throw new Error("The optional native package no-mistakes-darwin-arm64 is unavailable.");
    },
  );
  assert.equal(result, undefined);
  assert.equal(io.exitCode, 1);
  assert.match(io.error, /no-mistakes-darwin-arm64/);
  const stringIo = { exitCode: undefined, stderr: { write: (value) => (stringIo.error = value) } };
  launchNative(
    ["dependencies"],
    () => assert.fail("the CLI must not spawn without its matching platform package"),
    stringIo,
    process.kill,
    () => {
      throw "unavailable";
    },
  );
  assert.equal(stringIo.exitCode, 1);
  assert.equal(stringIo.error, "unavailable\n");
});

test("runs the CLI in-process via addon.runCli when available", async () => {
  const received = [];
  const io = { exitCode: undefined, stderr: { write: (value) => (io.error = value) } };
  await launchNative(
    ["--version"],
    undefined,
    io,
    process.kill,
    () => ({ addonPath: "/virtual/no-mistakes.node", cliPath: undefined }),
    () => ({
      runCli: async (args, ownProcess) => {
        received.push({ args, ownProcess });
        return 0;
      },
    }),
  );
  assert.deepEqual(received, [{ args: ["no-mistakes", "--version"], ownProcess: true }]);
  assert.equal(io.exitCode, 0);

  const rejectIo = { exitCode: undefined, stderr: { write: (value) => (rejectIo.error = value) } };
  await launchNative(
    ["--version"],
    undefined,
    rejectIo,
    process.kill,
    () => ({ addonPath: "/virtual/no-mistakes.node", cliPath: undefined }),
    () => ({
      runCli: async () => {
        throw new Error("runCli exploded");
      },
    }),
  );
  assert.equal(rejectIo.exitCode, 1);
  assert.match(rejectIo.error, /runCli exploded/);

  const loadFailIo = {
    exitCode: undefined,
    stderr: { write: (value) => (loadFailIo.error = value) },
  };
  assert.equal(
    launchNative(
      ["--version"],
      undefined,
      loadFailIo,
      process.kill,
      () => ({ addonPath: "/virtual/no-mistakes.node", cliPath: undefined }),
      () => {
        throw new Error("addon failed to load");
      },
    ),
    undefined,
  );
  assert.equal(loadFailIo.exitCode, 1);
  assert.match(loadFailIo.error, /addon failed to load/);

  const noCliIo = { exitCode: undefined, stderr: { write: (value) => (noCliIo.error = value) } };
  assert.equal(
    launchNative(
      ["--version"],
      undefined,
      noCliIo,
      process.kill,
      () => ({ addonPath: "/virtual/no-mistakes.node", cliPath: undefined }),
      () => ({}),
    ),
    undefined,
  );
  assert.equal(noCliIo.exitCode, 1);
  assert.match(noCliIo.error, /did not provide a CLI entrypoint/);
});

test(
  "the real addon writes dependency, dependent, symbol, and plan artifacts",
  { skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node"), timeout: 20_000 },
  async () => {
    const root = join(__dirname, "..", "..", "..", "fixtures", "napi", "real-addon-dependencies");
    const output = await mkdtemp(join(tmpdir(), "no-mistakes-planning-cli-"));
    const manifest = join(output, "changed-files.txt");
    try {
      await mkdir(output, { recursive: true, mode: 0o700 });
      await writeFile(manifest, "entry.ts\n");
      let stdout = "";
      await main(["--changed-files", manifest, "--output-dir", output], root, {
        stdout: { write: (value) => (stdout += value) },
      });
      assert.equal(stdout, "");
      for (const name of ["dependencies", "dependents", "symbols", "plan"]) {
        assert.equal(await readFile(join(output, `${name}.status`), "utf8"), "0\n");
        assert.notEqual(JSON.parse(await readFile(join(output, `${name}.json`), "utf8")), null);
      }
    } finally {
      await rm(output, { recursive: true, force: true });
    }
  },
);

test(
  "the npm launcher exits 124 at --timeout when a command blocks on a FIFO",
  {
    skip:
      process.platform === "win32" ||
      !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node"),
    timeout: 15_000,
  },
  async () => {
    const { execFileSync, spawnSync } = require("node:child_process");
    const dir = await mkdtemp(join(tmpdir(), "no-mistakes-fifo-timeout-"));
    const fifo = join(dir, "blocked.yml");
    const launcher = join(__dirname, "..", "bin", "no-mistakes.js");
    const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
    try {
      execFileSync("mkfifo", [fifo]);
      const result = spawnSync(
        process.execPath,
        [
          "-e",
          `const fs = require("node:fs");
const { launchNative } = require(${JSON.stringify(launcher)});
const p = launchNative(
  ["--timeout", "1", "check", "--root", ${JSON.stringify(dir)}, "--config", ${JSON.stringify(fifo)}],
  undefined,
  process,
  process.kill,
  () => ({ addonPath: ${JSON.stringify(addonPath)} }),
);
const writer = fs.openSync(${JSON.stringify(fifo)}, "w");
Promise.resolve(p).then(() => { fs.closeSync(writer); });`,
        ],
        { timeout: 10_000, encoding: "utf8" },
      );
      assert.equal(result.status, 124, `stderr: ${result.stderr}`);
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  },
);

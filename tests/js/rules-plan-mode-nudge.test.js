// no-mistakes-disable-file test-correspondence -- the hook ships in plugins/no-mistakes-rules/hooks, which installs as-is, so its suite stays out of the plugin
const assert = require("node:assert/strict");
const { execFile } = require("node:child_process");
const { mkdtemp, readFile, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const hooksDir = join(__dirname, "../../plugins/no-mistakes-rules/hooks");
const { NUDGE, run } = require("../../plugins/no-mistakes-rules/hooks/plan-mode-nudge.cjs");

async function withTemporary(body) {
  const directory = await mkdtemp(join(tmpdir(), "rules-plan-mode-nudge-"));
  try {
    await body(directory);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

const prompt = (mode, sessionId = "s1") =>
  JSON.stringify({
    hook_event_name: "UserPromptSubmit",
    permission_mode: mode,
    session_id: sessionId,
  });

test("plan-mode nudge adds its paragraph once per session, only in plan mode", async () => {
  await withTemporary(async (directory) => {
    assert.equal(run(prompt("default"), directory), "");
    assert.equal(run(prompt("acceptEdits"), directory), "");
    assert.equal(
      run(JSON.stringify({ hook_event_name: "UserPromptSubmit", session_id: "s1" }), directory),
      "",
    );
    assert.equal(run(prompt("plan"), directory), `${NUDGE}\n`);
    assert.equal(run(prompt("plan"), directory), "");
    assert.equal(run(prompt("plan", "s2"), directory), `${NUDGE}\n`);
  });
});

test("plan-mode nudge answers EnterPlanMode with additionalContext, sharing the session marker", async () => {
  await withTemporary(async (directory) => {
    const tool = (name, sessionId) =>
      JSON.stringify({ hook_event_name: "PostToolUse", tool_name: name, session_id: sessionId });
    assert.equal(run(tool("Read", "s3"), directory), "");
    assert.deepEqual(JSON.parse(run(tool("EnterPlanMode", "s3"), directory)), {
      hookSpecificOutput: { hookEventName: "PostToolUse", additionalContext: NUDGE },
    });
    assert.equal(run(prompt("plan", "s3"), directory), "");
  });
});

test("plan-mode nudge stays silent on input it cannot parse", () => {
  assert.equal(run("not json", tmpdir()), "");
  assert.equal(run(JSON.stringify({ hook_event_name: "SessionStart" }), tmpdir()), "");
});

function runCommand(command, path, directory, stdin) {
  return new Promise((resolve, reject) => {
    const child = execFile(
      "/bin/sh",
      ["-c", command],
      {
        env: {
          PATH: path,
          CLAUDE_PLUGIN_ROOT: join(hooksDir, ".."),
          TMPDIR: directory,
          TEMP: directory,
          TMP: directory,
        },
        timeout: 10000,
      },
      (error, stdout, stderr) => (error ? reject(error) : resolve({ stdout, stderr })),
    );
    // Without node the shell exits before reading its input.
    child.stdin.on("error", (error) => {
      if (error.code !== "EPIPE") reject(error);
    });
    child.stdin.end(stdin);
  });
}

test("plan-mode nudge runs through the manifest's command, and is silent without node", async () => {
  await withTemporary(async (directory) => {
    const manifest = JSON.parse(await readFile(join(hooksDir, "hooks.json"), "utf8"));
    const commands = new Set(
      Object.values(manifest.hooks).flatMap((entries) =>
        entries.flatMap((entry) => entry.hooks.map((hook) => hook.command)),
      ),
    );
    assert.equal(commands.size, 1);
    const [command] = commands;
    const withNode = await runCommand(
      command,
      dirname(process.execPath),
      directory,
      prompt("plan", "s4"),
    );
    assert.deepEqual(withNode, { stdout: `${NUDGE}\n`, stderr: "" });
    const withoutNode = await runCommand(command, directory, directory, prompt("plan", "s5"));
    assert.deepEqual(withoutNode, { stdout: "", stderr: "" });
  });
});

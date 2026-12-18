const assert = require("node:assert/strict");
const { execFile } = require("node:child_process");
const { mkdtemp, readFile, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const hooksDir = join(__dirname, "../../plugins/no-mistakes-rules/hooks");
const { NUDGE, run } = require(join(hooksDir, "plan-mode-nudge.cjs"));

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

test("plan-mode nudge runs as the hook command reads it, from stdin", async () => {
  await withTemporary(async (directory) => {
    const manifest = JSON.parse(await readFile(join(hooksDir, "hooks.json"), "utf8"));
    const commands = Object.values(manifest.hooks).flatMap((entries) =>
      entries.flatMap((entry) => entry.hooks.map((hook) => hook.command)),
    );
    assert.deepEqual(
      new Set(commands),
      new Set(['node "${CLAUDE_PLUGIN_ROOT}/hooks/plan-mode-nudge.cjs"']),
    );
    const stdout = await new Promise((resolve, reject) => {
      const child = execFile(
        process.execPath,
        [join(hooksDir, "plan-mode-nudge.cjs")],
        {
          env: { ...process.env, TMPDIR: directory, TEMP: directory, TMP: directory },
          timeout: 10000,
        },
        (error, out) => (error ? reject(error) : resolve(out)),
      );
      child.stdin.end(prompt("plan", "s4"));
    });
    assert.equal(stdout, `${NUDGE}\n`);
  });
});

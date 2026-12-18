#!/usr/bin/env node
// Adds one paragraph to the agent's context the first time a session is in
// plan mode, so a plan is checked against the matching *-rules skills before
// it is presented. Silent in every other mode, and after the first time in a
// session. See README "Plan-mode reminder".
const { closeSync, openSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");

const NUDGE =
  "Plan mode (no-mistakes-rules): before you present the plan, load each *-rules skill " +
  "that matches what the plan will change (code, tests, SQL, migrations, CI workflows, " +
  "background jobs, infrastructure, or dependencies) with the Skill tool, and check the " +
  "plan against its rules. Skip this when the plan changes no code.";

/** The context to add for one hook input, or null when nothing is added. */
function nudgeFor(input) {
  const event = input.hook_event_name;
  if (event === "UserPromptSubmit") {
    return input.permission_mode === "plan" ? NUDGE : null;
  }
  if (event === "PostToolUse" && input.tool_name === "EnterPlanMode") return NUDGE;
  return null;
}

/** True the first time it is called for a session id; false after that. */
function firstInSession(sessionId, directory) {
  const id = String(sessionId ?? "").replace(/[^A-Za-z0-9_-]/g, "");
  if (!id) return true;
  try {
    closeSync(openSync(join(directory, `no-mistakes-rules-plan-nudge-${id}`), "wx"));
    return true;
  } catch (error) {
    // An unwritable temp dir repeats the nudge rather than dropping it.
    return error.code !== "EEXIST";
  }
}

/** The hook's stdout for one raw input, or "" for none. */
function run(raw, directory = tmpdir()) {
  let input;
  try {
    input = JSON.parse(raw);
  } catch {
    return "";
  }
  const nudge = nudgeFor(input);
  if (!nudge || !firstInSession(input.session_id, directory)) return "";
  if (input.hook_event_name === "UserPromptSubmit") return `${nudge}\n`;
  return `${JSON.stringify({
    hookSpecificOutput: { hookEventName: input.hook_event_name, additionalContext: nudge },
  })}\n`;
}

if (require.main === module) {
  let raw = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (chunk) => {
    raw += chunk;
  });
  process.stdin.on("end", () => {
    process.stdout.write(run(raw));
  });
}

module.exports = { NUDGE, run };

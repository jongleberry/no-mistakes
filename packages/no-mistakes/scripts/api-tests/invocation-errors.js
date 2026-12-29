const { assert, test, readFileSync, join, packageRoot } = require("./context");
const { decorateInvocationError } = require(join(packageRoot, "invocation-errors.js"));

const MARKER = "\nno-mistakes-error-json: ";

test("lock failures expose a code and structured details without the marker text", () => {
  const details = {
    kind: "lock_busy",
    phase: "invocation.lock",
    message: "another no-mistakes invocation is already running (held by pid 4242)",
    exitCode: 75,
    holder: { pid: 4242, cwd: "/work/other-repo", command: "no-mistakes check" },
  };
  const error = new Error(`${details.message}${MARKER}${JSON.stringify(details)}`);
  assert.equal(decorateInvocationError(error), error);
  assert.equal(error.message, details.message);
  assert.equal(error.code, "NO_MISTAKES_LOCK_BUSY");
  assert.deepEqual(error.details, details);
});

test("deadline and lock timeout kinds map to distinct codes", () => {
  const lockTimeoutDetails = {
    kind: "lock_timeout",
    phase: "invocation.lock",
    message:
      "timed out after 30 seconds waiting for another no-mistakes invocation (held by pid 4242). Set lockTimeout in seconds to control this wait (0 waits indefinitely). timeout in seconds limits the command itself.",
    exitCode: 75,
    holder: { pid: 4242, cwd: "/work/other-repo", command: "no-mistakes check" },
  };
  const lockTimeoutError = decorateInvocationError(
    new Error(`${lockTimeoutDetails.message}${MARKER}${JSON.stringify(lockTimeoutDetails)}`),
  );
  assert.equal(lockTimeoutError.code, "NO_MISTAKES_LOCK_TIMEOUT");
  assert.equal(lockTimeoutError.message, lockTimeoutDetails.message);
  assert.match(lockTimeoutError.message, /lockTimeout in seconds/);
  assert.match(lockTimeoutError.message, /timeout in seconds limits the command itself/);
  assert.deepEqual(lockTimeoutError.details, lockTimeoutDetails);

  const deadlineError = decorateInvocationError(
    new Error(`x${MARKER}${JSON.stringify({ kind: "deadline", exitCode: 124 })}`),
  );
  assert.equal(deadlineError.code, "NO_MISTAKES_DEADLINE");
  assert.equal(deadlineError.details.exitCode, 124);
});

test("errors without a report, or with an unreadable one, are left untouched", () => {
  const plain = new Error("boom");
  assert.equal(decorateInvocationError(plain).code, undefined);
  const garbled = new Error(`boom${MARKER}{not json`);
  decorateInvocationError(garbled);
  assert.equal(garbled.code, undefined);
  assert.ok(garbled.message.includes("not json"));
  assert.equal(decorateInvocationError("not an error"), "not an error");
});

test("lockStatus and structured invocation errors have public declarations", () => {
  const types = readFileSync(join(packageRoot, "invocation-types.d.ts"), "utf8");
  assert.match(types, /export interface LockStatus \{/);
  assert.match(types, /export type LockState = "held" \| "free" \| "unavailable";/);
  assert.match(types, /state: LockState;/);
  assert.match(types, /lockFile: string \| null;/);
  assert.match(types, /export interface LockHolder \{/);
  assert.match(
    types,
    /export type InvocationErrorKind = "lock_busy" \| "lock_timeout" \| "deadline";/,
  );
  assert.match(types, /export interface InvocationErrorDetails \{/);
  assert.match(types, /export interface InvocationError extends Error \{/);
  assert.match(
    readFileSync(join(packageRoot, "index-ci-infra.d.ts"), "utf8"),
    /export function lockStatus\(\): Promise<import\("\.\/invocation-types"\)\.LockStatus>;/,
  );
});

test("skill APIs have public declarations and take no invocation options", () => {
  const types = readFileSync(join(packageRoot, "skill-types.d.ts"), "utf8");
  assert.match(types, /export interface SkillSummary \{\n  name: string;\n  description: string;/);
  assert.match(types, /export interface SkillList \{\n  skills: SkillSummary\[\];/);
  assert.match(types, /export interface GetSkillOptions \{[\s\S]*?name: string;/);
  assert.match(
    types,
    /export interface SkillDocument extends SkillSummary \{[\s\S]*?text: string;/,
  );
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export \* from "\.\/skill-types"/,
  );
  const api = readFileSync(join(packageRoot, "index-ci-infra.d.ts"), "utf8");
  assert.match(
    api,
    /export function listSkills\(\): Promise<import\("\.\/skill-types"\)\.SkillList>;/,
  );
  assert.match(
    api,
    /export function getSkill\(\n  options: import\("\.\/skill-types"\)\.GetSkillOptions,\n\): Promise<import\("\.\/skill-types"\)\.SkillDocument>;/,
  );
});

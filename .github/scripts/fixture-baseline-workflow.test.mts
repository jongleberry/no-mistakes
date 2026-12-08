import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";

test("AST analysis requires an empty fixture baseline without a distinct base", () => {
  const workflow = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml"));
  const step = workflow.jobs["ast-analysis"].steps.find(({ name }) => name === "Run ast-grep scan");
  const head = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
  const base = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
  const commands = [
    'GITHUB_OUTPUT="$(mktemp)"',
    `trap 'rm -f "$GITHUB_OUTPUT"' EXIT`,
    'node() { printf "%s\\n" "$TEST_BASE"; }',
    'git() { if [[ "$1" != cat-file ]]; then printf "%s\\n" "$*"; fi; }',
    "ast-grep() { :; }",
    'python3() { printf "%s\\n" "$*"; }',
    step.run,
    'cat "$GITHUB_OUTPUT"',
  ].join("\n");

  const baselineCheck = ".ast-grep/check-inline-fixture-writes.py";
  for (const [resolvedBase, expected] of [
    ["", `${baselineCheck} --require-empty-baseline`],
    ["0".repeat(40), `${baselineCheck} --require-empty-baseline`],
    [head, `${baselineCheck} --require-empty-baseline`],
    [base, `${baselineCheck} --base ${base}`],
  ]) {
    const child = spawnSync("bash", ["-eu", "-c", commands], {
      encoding: "utf8",
      env: {
        ...process.env,
        GITHUB_EVENT_NAME: "push",
        GITHUB_REPOSITORY: "sample/widgets",
        GITHUB_REF_NAME: "main",
        GITHUB_RUN_ID: "400",
        HEAD_SHA: head,
        PR_BASE_SHA: "",
        TEST_BASE: resolvedBase,
      },
    });
    assert.equal(child.status, 0, child.stderr);
    const outputBase = resolvedBase === base ? base : "";
    assert.equal(
      child.stdout.trim(),
      `${expected}\nbase-sha=${outputBase}`,
      `resolved base: ${resolvedBase || "(empty)"}`,
    );
  }
});

test("AST analysis gates raw path strings with BASE_SHA shrink check when available", () => {
  const workflow = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml"));
  const scanStep = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Run ast-grep scan",
  );
  assert.match(scanStep.run, /--off=no-raw-path-string-outside-platform-crate/);

  const step = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Verify raw path string baseline",
  );
  assert.ok(step, "expected Verify raw path string baseline step");

  const base = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
  const script = [
    'git() { if [[ "$1" != cat-file ]]; then printf "%s\\n" "$*"; fi; }',
    'python3() { printf "%s\\n" "$*"; }',
    step.run,
  ].join("\n");

  const baselineCheck = ".ast-grep/check-raw-path-strings.py";
  for (const [envBase, expected] of [
    ["", baselineCheck],
    ["0".repeat(40), baselineCheck],
    [base, `${baselineCheck} --base ${base}`],
  ]) {
    const child = spawnSync("bash", ["-eu", "-c", script], {
      encoding: "utf8",
      env: { ...process.env, BASE_SHA: envBase },
    });
    assert.equal(child.status, 0, child.stderr);
    assert.equal(child.stdout.trim(), expected, `BASE_SHA=${envBase}`);
  }
});

test("raw path checker rejects a broken scan with no rows and stderr", () => {
  const script = path.join(import.meta.dirname, "../../.ast-grep/check-raw-path-strings.py");
  const harness = `
import contextlib
import importlib.util
import io
import subprocess
import sys

spec = importlib.util.spec_from_file_location("check_raw_path_strings", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

def fake_run(args):
    return subprocess.CompletedProcess(args, 1, "", "error: broken rule\\n")

module.run = fake_run
stderr = io.StringIO()
with contextlib.redirect_stderr(stderr):
    try:
        module.scan_counts()
    except SystemExit as error:
        assert error.code == 1
    else:
        raise AssertionError("scan_counts accepted a broken scan")
assert "error: broken rule" in stderr.getvalue()
`;
  const child = spawnSync("python3", ["-c", harness, script], { encoding: "utf8" });
  assert.equal(child.status, 0, child.stderr);
});

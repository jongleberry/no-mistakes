import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { identity } from "./consumer-known-findings.mts";
import { readWorkflow } from "./workflow-contract.mts";

const json = (file) => JSON.parse(readFileSync(path.join(import.meta.dirname, file), "utf8"));
const rules = json("fixtures/consumer-known-findings/rules.json");
const { report } = json("fixtures/consumer-check/cases.json");
const step = readWorkflow(path.resolve(import.meta.dirname, "../workflows/consumer-check.yml"))
  .jobs.check.steps.find(({ name }) => name === "Run no-mistakes check");
const listed = [rules.lock, rules.unresolved, rules.statement, rules.catalog];

function gate(t, findings, { known = listed, fields = {}, status = 1 } = {}) {
  const cwd = mkdtempSync(path.join(os.tmpdir(), "consumer-known-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(path.join(cwd, "consumer"));
  symlinkSync(path.resolve(import.meta.dirname, "../.."), path.join(cwd, "tools"));
  const list = path.join(cwd, "known.json");
  writeFileSync(list, JSON.stringify(known.map((finding) => ({ rule: finding.rule, finding: identity(finding) }))));
  const summary = path.join(cwd, "summary");
  const result = spawnSync("bash", ["-c", step.run], {
    cwd,
    encoding: "utf8",
    env: {
      ...process.env,
      RUNNER_TEMP: path.join(import.meta.dirname, "fixtures/consumer-check"),
      GITHUB_STEP_SUMMARY: summary,
      KNOWN_FINDINGS: list,
      CHECK_STATUS: String(status),
      REPORT: JSON.stringify({ ...report, rules: findings, ...fields }),
    },
  });
  return { ...result, summary: existsSync(summary) ? readFileSync(summary, "utf8") : "" };
}

test("known findings pass with and without baseline shrinkage", (t) => {
  const alone = gate(t, listed);
  assert.equal(alone.status, 0, alone.stderr);
  assert.match(alone.stdout, /Accepted 4 known finding\(s\)/);
  assert.match(alone.summary, /Only known findings remain/);
  const shrunk = gate(t, [rules.stale, ...listed]);
  assert.equal(shrunk.status, 0, shrunk.stderr);
  assert.match(shrunk.summary, /Consumer baseline shrank/);
});

test("a known finding survives a moved line", (t) => {
  const result = gate(t, [{ ...rules.lock, line: 40 }]);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Known postgres-bounded-statements finding [0-9a-f]{12} is no longer reported/);
});

test("a clean check names every listed finding that is gone", (t) => {
  const result = gate(t, [], { status: 0 });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout.match(/is no longer reported/g)?.length, listed.length);
  assert.equal(result.summary, "");
});

test("shared baseline shrinkage alone asks for a refresh", (t) => {
  const result = gate(t, [], { fields: { baselineRatchet: { new: [], stale: [{ count: 1 }] } } });
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.summary, /Consumer baseline shrank/);
});

test("anything that is not listed still fails", (t) => {
  const cases = {
    "another file": [...listed, { ...rules.statement, file: "garden/other.mts" }],
    "another target": [...listed, { ...rules.statement, target: "table:beds" }],
    "a second finding in the same place": [...listed, { ...rules.statement, line: 30 }],
    "another lock": [...listed, { ...rules.lock, message: rules.lock.message.replace("#1", "#2") }],
    "more catalog growth": [{ ...rules.catalog, message: rules.catalog.message.replace("to 3", "to 4") }],
    "another catalog object": [{ ...rules.catalog, message: rules.catalog.message.replace("@996b", "@aaaa") }],
    "more unresolved inputs": [{ ...rules.unresolved, message: rules.unresolved.message.replace("1 current", "2 current") }],
  };
  for (const [name, findings] of Object.entries(cases)) {
    const result = gate(t, findings);
    assert.equal(result.status, 1, name + result.stdout);
    assert.equal(result.summary, "", name);
  }
  assert.equal(gate(t, listed, { fields: { warnings: [{ message: "unreadable file" }] } }).status, 1);
  assert.equal(gate(t, listed, { fields: { incomplete: ["garden"] } }).status, 1);
  assert.equal(gate(t, []).status, 1);
});

test("only the vouchington leg uses the checked-in list", () => {
  assert.equal(
    step.env.KNOWN_FINDINGS,
    "${{ matrix.repo == 'vouchington/vouchington' && '../tools/.github/scripts/consumer-known-findings.json' || '' }}",
  );
  for (const entry of json("consumer-known-findings.json")) {
    assert.deepEqual(Object.keys(entry), ["rule", "finding"]);
    assert.match(entry.finding, /^[0-9a-f]{64}$/);
  }
});

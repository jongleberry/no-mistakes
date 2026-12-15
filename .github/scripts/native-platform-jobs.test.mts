// ci-tag: windows-native
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow, workflowJob } from "./workflow-contract.mts";
const source = readFileSync(path.resolve(import.meta.dirname, "../workflows/ci.yml"), "utf8");
const job = (name) => workflowJob(source, name);
const stepNames = (body) => [...body.matchAll(/^      - name: (.+)$/gm)].map((match) => match[1]);
const families = ["native-test-build", "native-rust-tests", "native-api-tests"];

test("the macOS jobs retain the Windows build and test phases on parallel runners", () => {
  for (const [windowsJobs, run] of [
    [["native-api-tests"], "native-api-tests"],
    [["native-test-build", "native-rust-tests"], "native-rust-tests"],
  ]) {
    const windows = windowsJobs.map(job);
    if (windowsJobs.length === 1) assert.match(windows[0], /^    needs: changes$/m);
    else assert.ok(windows[1].includes(`    needs: [changes, ${windowsJobs[0]}]`));
    const macos = job(`${run}-macos`);
    assert.match(macos, /^    needs: changes$/m);
    const expected = new Set(
      windows
        .flatMap(stepNames)
        .filter((name) => name !== "Exclude workspace from Microsoft Defender"),
    );
    if (run === "native-rust-tests") {
      expected.add("Set up pnpm and Node.js (attempt 1 of 2)");
      expected.add("Back off before Node.js setup attempt 2 of 2");
      expected.add("Retry pnpm and Node.js setup");
      expected.add("Test native build diagnostics");
    }

    const names = stepNames(macos);
    assert.equal(names.length, expected.size, run);
    assert.deepEqual(new Set(names), expected, run);
    for (const [body, os] of [
      ...windows.map((body) => [body, "windows-2025"]),
      [macos, "macos-15"],
    ]) {
      const runners = [...body.matchAll(/^          (?:- |  )os: (.+)$/gm)];
      assert.ok(runners.length > 0);
      assert.ok(runners.every((row) => row[1] === os));
      assert.doesNotMatch(body, /NO_MISTAKES_BUILD_NAPI/);
      assert.doesNotMatch(body, /^    if: .*docs-only/m);
    }
  }
});

test("native jobs use one job for each native test suite", () => {
  for (const [name, windowsCount] of [
    ["native-rust-tests", 1],
    ["native-api-tests", 1],
  ]) {
    for (const [suffix, count] of [
      ["", windowsCount],
      ["-macos", 1],
    ]) {
      const body = job(name + suffix);
      const partitions = [...body.matchAll(/shard:\s+(\d+)\s+total:\s+(\d+)/g)].map((row) => [
        Number(row[1]),
        Number(row[2]),
      ]);
      assert.deepEqual(
        partitions,
        Array.from({ length: count }, (_, offset) => [offset + 1, count]),
      );
      assert.ok(body.includes("${{ matrix.shard }} ${{ matrix.total }}"));
      if (name === "native-api-tests") {
        assert.match(body, /python .github\/scripts\/download-native-runtime.py/);
      } else {
        assert.match(body, /actions\/download-artifact@[a-f0-9]{40}/);
      }
    }
  }
  for (const suffix of ["", "-macos"]) {
    const rust = job(`native-rust-tests${suffix}`);
    assert.match(rust, /target\/native-rust-shard\.json/);
    assert.match(rust, /target\/native-rust-results\.jsonl/);
    const api = job(`native-api-tests${suffix}`);
    assert.match(api, /target\/native-api-inventory\.json/);
    assert.match(api, /target\/native-api-shard\.json/);
  }
});

test("Tests with coverage requires the Windows phases and both macOS build-and-test jobs", () => {
  const body = job("tests-gate");
  const needs = body
    .match(/needs:\s*\[([^\]]+)\]/)[1]
    .split(",")
    .map((name) => name.trim())
    .filter(Boolean);
  for (const name of [
    "changes",
    ...families,
    "native-api-tests-macos",
    "native-rust-tests-macos",
  ]) {
    assert.ok(needs.includes(name), name);
  }
  assert.match(body, /name: Tests with coverage\n/);
  assert.match(
    body,
    /^    if: \$\{\{ !\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\) && !cancelled\(\) \}\}$/m,
  );
});

test("main runs every crate command and both platforms without a package selector", () => {
  const ci = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml")).jobs;
  const rust = readWorkflow(path.join(import.meta.dirname, "../workflows/rust-main.yml")).jobs;
  for (const id of ["crate-tests", "napi-tests", "docs-tests"]) {
    const suite = rust[id];
    assert.equal(suite.if, undefined);
    for (const check of ci[id].steps.filter(
      (s) => s.name.startsWith("Test the ") || s.name === "Run Rust doctests",
    )) {
      const match = suite.steps.find((s) => s.run === check.run);
      assert.ok(match, check.name);
      assert.equal(match.if, undefined);
      assert.equal(match.env?.COVERAGE_PACKAGES, undefined);
    }
  }
  for (const id of ["native-api", "native-tests"]) {
    assert.deepEqual(
      rust[id].strategy.matrix.include.map((item) => item.os),
      ["windows-2025", "macos-15"],
    );
    assert.equal(rust[id].if, undefined);
  }
  assert.ok(
    rust["native-api"].steps.some(
      (s) => s.run === "node .github/scripts/native-api-shards.mts 1 1",
    ),
  );
  assert.ok(
    rust["native-tests"].steps.some(
      (s) => s.run === "node .github/scripts/native-test-archive.mts run 1 1",
    ),
  );
});

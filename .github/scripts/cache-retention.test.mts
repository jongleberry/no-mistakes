import assert from "node:assert/strict";
import seeds from "../../test-cases/cache-retention/pr-seeds.json" with { type: "json" };
import retiredStandaloneMacos from "../../test-cases/cache-retention/retired-standalone-macos-dependencies.json" with { type: "json" };
import coverageWorkspaceGenerations from "../../test-cases/cache-retention/coverage-workspace-generations.json" with { type: "json" };
import criticalPathBudget from "../../test-cases/cache-retention/critical-path-budget.json" with { type: "json" };
import orphanCoverageExecutables from "../../test-cases/cache-retention/orphan-coverage-executables.json" with { type: "json" };
import supersededWorkspaceExecutable from "../../test-cases/cache-retention/superseded-workspace-executable.json" with { type: "json" };
import unusedLinuxRuntimeVariants from "../../test-cases/cache-retention/unused-linux-runtime-variants.json" with { type: "json" };
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";
import audit8843 from "../../test-cases/cache-retention/audit-8843.json" with { type: "json" };
import benchmark from "../../test-cases/cache-retention/benchmark-completed.json" with { type: "json" };
import {
  plan,
  collect,
  main,
  retain,
  trustedEvent,
  summary,
  failureSummary,
} from "./cache-retention.mts";
const root = path.resolve(import.meta.dirname, "../..");
const fixture = JSON.parse(
  readFileSync(path.join(root, "test-cases/cache-retention/scenarios.json"), "utf8"),
);
const audit = JSON.parse(
  readFileSync(path.join(root, "test-cases/cache-retention/audit.json"), "utf8"),
);

test("closed PR records and older main versions are pruned while open PR and unknown caches survive", () => {
  const result = plan(fixture.versions, fixture.states, 400);
  assert.deepEqual(
    result.remove.map((cache) => cache.id),
    [1, 4],
  );
  assert.deepEqual(
    result.kept.map((cache) => cache.id),
    [2],
  );
  assert.equal(result.after, 300);
  assert.equal(result.withinBudget, true);
  assert.deepEqual(
    plan([...fixture.versions].reverse(), fixture.states, 400).remove,
    result.remove,
  );
  assert.deepEqual(
    plan(
      fixture.versions.filter((cache) => !result.remove.some((item) => item.id === cache.id)),
      fixture.states,
      undefined,
      fixture.sourceRunStates,
    ).remove,
    [],
  );
});

test("only the newest main instrumented library executable is retained", () => {
  const key = "coverage-lib-executable-v2-coverage-workspace-v3-Linux-X64-";
  const current = { ...fixture.versions[1], key: key + "current" };
  const older = {
    ...current,
    id: current.id + 1000,
    key: key + "older",
    created_at: "2024-01-01T00:00:00Z",
  };
  const result = plan([older, current], {});
  assert.deepEqual(
    result.remove.map(({ id }) => id),
    [older.id],
  );
  assert.deepEqual(
    result.kept.map(({ id }) => id),
    [current.id],
  );
});

test("compatible shared dependencies retire legacy copies without merging compiler or RUSTFLAGS variants", () => {
  const result = plan(fixture.dependencies, {});
  assert.deepEqual(
    result.remove.map((cache) => cache.id),
    [12],
  );
  assert.deepEqual(
    result.kept.map((cache) => cache.id).sort((a, b) => a - b),
    [11, 13, 14, 15],
  );
  const withoutCommon = fixture.dependencies.filter((cache) => cache.id !== 11);
  assert.deepEqual(plan(withoutCommon, {}).remove, []);
});

test("real 35-entry audit can reach the 8 GiB snapshot budget while preserving all open PR records", () => {
  assert.equal(audit.total_count, 35);
  const result = plan(audit.actions_caches, fixture.states);
  assert.ok(result.withinBudget, summary(result));
  assert.equal(result.remove.filter((cache) => cache.ref === "refs/pull/3329/merge").length, 5);
  assert.equal(result.remove.filter((cache) => cache.ref === "refs/pull/3328/merge").length, 0);
  assert.ok(result.before > 10 * 1024 ** 3);
  const release = audit.actions_caches.find((cache) =>
    cache.key.startsWith("v0-rust-rust-quality-release-check-v1-"),
  );
  assert.ok(release);
  assert.equal(
    result.remove.some((cache) => cache.id === release.id),
    false,
  );
  assert.equal(
    result.kept.find((cache) => cache.id === release.id)?.family,
    "dependencies:rust-quality-release-check-v1:Linux-x64:60dbc5ca",
  );
  const pnpm = audit.actions_caches.filter((cache) => cache.key.startsWith("pnpm-"));
  assert.equal(
    result.remove.some((cache) => pnpm.some((item) => item.id === cache.id)),
    false,
  );
  assert.match(summary(result), /New saves after the listing are not included/);
});

test("unprunable current families report excess instead of deleting protected records", () => {
  const result = plan(fixture.versions, fixture.states, 1);
  assert.equal(result.withinBudget, false);
  assert.match(summary(result), /protected/);
});

test("incomplete and duplicate paginated inventories fail before deletions", async () => {
  for (const total_count of [1001, 6])
    await assert.rejects(
      collect(async () => ({ total_count, actions_caches: fixture.versions })),
      /incomplete/,
    );
  const duplicatePage = Array.from({ length: 100 }, (_, index) => ({
    ...fixture.versions[0],
    id: index + 1,
  }));
  let calls = 0;
  await assert.rejects(
    collect(async () => {
      calls++;
      return { total_count: 200, actions_caches: duplicatePage };
    }),
    /changed while paging/,
  );
  assert.equal(calls, 2);
});

test("complete multi-page listings read each page once and dry-run never deletes", async () => {
  const caches = Array.from({ length: 101 }, (_, index) => ({
    ...fixture.versions[0],
    id: index + 1,
  }));
  const pages = [];
  const result = await collect(async (_, route) => {
    pages.push(route);
    return {
      total_count: 101,
      actions_caches: pages.length === 1 ? caches.slice(0, 100) : caches.slice(100),
    };
  });
  assert.equal(result.length, 101);
  assert.equal(pages.length, 2);
  const requests = [];
  await retain(async (method, route) => {
    requests.push([method, route]);
    if (route.startsWith("/actions/caches?"))
      return { total_count: fixture.versions.length, actions_caches: fixture.versions };
    return { state: fixture.states[route.split("/").pop()] };
  });
  assert.equal(requests.filter(([method]) => method === "DELETE").length, 0);
});

test("apply deletes only planned IDs after resolving all referenced pull requests", async () => {
  const requests = [];
  const result = await retain(async (method, route) => {
    requests.push([method, route]);
    if (route.startsWith("/actions/caches?"))
      return { total_count: fixture.versions.length, actions_caches: fixture.versions };
    if (route.startsWith("/pulls/")) return { state: fixture.states[route.split("/").pop()] };
    return {};
  }, true);
  assert.deepEqual(
    requests.filter(([method]) => method === "DELETE").map(([, route]) => route),
    ["/actions/caches/1", "/actions/caches/4"],
  );
  assert.ok(result.applied);
  const lastGet = requests.map(([method]) => method).lastIndexOf("GET");
  assert.ok(lastGet < requests.findIndex(([method]) => method === "DELETE"));
});

test("trusted events reject PR workflow runs, foreign repositories and non-main dispatches", () => {
  const repository = "example/widgets";
  assert.ok(trustedEvent("workflow_run", fixture.events.workflow, repository, "refs/heads/main"));
  assert.ok(trustedEvent("pull_request", fixture.events.closed, repository, "refs/heads/main"));
  assert.ok(trustedEvent("workflow_dispatch", {}, repository, "refs/heads/main"));
  assert.equal(trustedEvent("workflow_dispatch", {}, repository, "refs/heads/topic"), false);
  for (const field of ["event", "head_branch", "path"])
    assert.equal(
      trustedEvent(
        "workflow_run",
        { workflow_run: { ...fixture.events.workflow.workflow_run, [field]: "untrusted" } },
        repository,
        "refs/heads/main",
      ),
      false,
    );
  assert.equal(
    trustedEvent("workflow_run", fixture.events.workflow, "other/repository", "refs/heads/main"),
    false,
  );
  assert.equal(
    trustedEvent(
      "pull_request",
      { ...fixture.events.closed, action: "opened" },
      repository,
      "refs/heads/main",
    ),
    false,
  );
  const fork = {
    ...fixture.events.closed,
    pull_request: {
      ...fixture.events.closed.pull_request,
      head: { repo: { full_name: "fork/widgets" } },
    },
  };
  assert.equal(trustedEvent("pull_request", fork, repository, "refs/heads/main"), false);
  assert.equal(
    trustedEvent("pull_request_target", fixture.events.closed, repository, "refs/heads/main"),
    false,
  );
});

test("benchmark completion accepts only the trusted workflow name and path from a main push", () => {
  const repository = "example/widgets";
  const ref = "refs/heads/main";
  const run = benchmark.workflow_run;
  assert.equal(trustedEvent("workflow_run", benchmark, repository, ref), true);
  assert.equal(
    trustedEvent(
      "workflow_run",
      { ...benchmark, workflow_run: { ...run, conclusion: "cancelled" } },
      repository,
      ref,
    ),
    true,
  );
  assert.equal(
    trustedEvent("workflow_run", { ...benchmark, action: "requested" }, repository, ref),
    false,
  );
  const rejectedRuns = [
    { name: "Test CI" },
    { path: ".github/workflows/ci.yml" },
    { event: "pull_request" },
    { head_branch: "feature" },
    { repository: { full_name: "foreign/widgets" } },
    { head_repository: { full_name: "foreign/widgets" } },
    { status: "in_progress", conclusion: null },
  ];
  for (const rejected of rejectedRuns)
    assert.equal(
      trustedEvent(
        "workflow_run",
        { ...benchmark, workflow_run: { ...run, ...rejected } },
        repository,
        ref,
      ),
      false,
      JSON.stringify(rejected),
    );
});

test("cache retention subscribes to both producer workflows on completion of main runs", () => {
  const workflow = readWorkflow(path.join(root, ".github/workflows/cache-retention.yml"));
  assert.deepEqual(workflow.on.workflow_run, {
    workflows: ["Test CI", "Benchmarks"],
    branches: ["main"],
    types: ["completed"],
  });
});

test("retention workflow executes only trusted sparse policy with isolated write permissions", () => {
  const workflow = readFileSync(path.join(root, ".github/workflows/cache-retention.yml"), "utf8");
  assert.match(
    workflow,
    /ref: \$\{\{ github\.event_name == 'pull_request' && 'refs\/heads\/main' \|\| github\.workflow_sha \}\}/,
  );
  assert.match(
    workflow,
    /github\.event\.pull_request\.head\.repo\.full_name == github\.repository/,
  );
  assert.match(workflow, /github\.actor != 'dependabot\[bot\]'/);
  assert.match(workflow, /persist-credentials: false/);
  assert.match(workflow, /sparse-checkout: \.github\/scripts\/cache-retention.mts/);
  assert.match(workflow, /actions: write/);
  assert.match(workflow, /pull_request:\n    branches: \[main\]\n    types: \[closed\]/);
  assert.doesNotMatch(workflow, /pull_request_target/);
  assert.doesNotMatch(
    workflow,
    /ref: [^\n]*pull_request\.head|npm install|schedule:|cancel-in-progress:/,
  );
  assert.match(workflow, /runs-on: ubuntu-slim/);
  assert.match(workflow, /uses: pnpm\/setup@[a-f0-9]{40}/);
  assert.match(workflow, /version: 11\.24\.0/);
  assert.match(workflow, /runtime: node@24/);
  assert.match(workflow, /cache: false/);
  assert.match(workflow, /install: false/);
  assert.match(workflow, /workflow_call:[\s\S]*best_effort:[\s\S]*default: false/);
  assert.match(workflow, /continue-on-error: \$\{\{ inputs.best_effort \|\| false \}\}/);
});

test("malformed metadata and unresolved PR state never reach deletion", async () => {
  assert.throws(
    () => plan([...fixture.versions, fixture.versions[0]], fixture.states),
    /duplicate/,
  );
  const requests = [];
  await assert.rejects(
    retain(async (method, route) => {
      requests.push(method);
      if (route.startsWith("/actions/caches?"))
        return { total_count: fixture.versions.length, actions_caches: fixture.versions };
      return { state: "unknown" };
    }, true),
    /state is unknown/,
  );
  assert.equal(requests.includes("DELETE"), false);
});

test("reusable main-push callers must match both repository and payload branch", () => {
  const repository = "example/widgets";
  assert.ok(trustedEvent("push", fixture.events.push, repository, "refs/heads/main"));
  assert.equal(
    trustedEvent("push", fixture.events.push, "foreign/repository", "refs/heads/main"),
    false,
  );
  assert.equal(trustedEvent("push", fixture.events.push, repository, "refs/heads/topic"), false);
  assert.equal(
    trustedEvent(
      "push",
      { ...fixture.events.push, ref: "refs/heads/topic" },
      repository,
      "refs/heads/main",
    ),
    false,
  );
  assert.equal(
    trustedEvent("push", { ref: "refs/heads/main" }, repository, "refs/heads/main"),
    false,
  );
});

test("API failures stay failures and publish unknown budget diagnostics for best-effort callers", async () => {
  await assert.rejects(
    retain(async () => {
      throw new Error("API unavailable");
    }, true),
    /API unavailable/,
  );
  assert.match(failureSummary("API unavailable"), /API unavailable/);
  assert.match(failureSummary("API unavailable"), /Budget unknown/);
});

test("benchmark handoff versions and verified Swatinem benchmark keys retain newest main records", () => {
  const result = plan(fixture.benchmarks, fixture.states, undefined, fixture.sourceRunStates);
  assert.deepEqual(
    result.remove.map((cache) => cache.id),
    [21, 31],
  );
  assert.deepEqual(
    result.kept.map((cache) => cache.id).sort((a, b) => a - b),
    [22, 32],
  );
  assert.equal(
    result.remove.some((cache) => cache.id === 23),
    false,
  );
  assert.deepEqual(
    plan(
      fixture.benchmarks.filter((cache) => !result.remove.some((item) => item.id === cache.id)),
      fixture.states,
      undefined,
      fixture.sourceRunStates,
    ).remove,
    [],
  );
});

test("only known retired main producer dependency copies are deleted", () => {
  const retired = JSON.parse(
    readFileSync(
      path.join(root, "test-cases/cache-retention/retired-producer-dependencies.json"),
      "utf8",
    ),
  );
  const result = plan([...retired.obsolete, ...retired.protected], fixture.states);
  assert.deepEqual(
    result.remove.map((cache) => cache.id).sort((a, b) => a - b),
    retired.obsolete.map((cache) => cache.id).sort((a, b) => a - b),
  );
  for (const cache of retired.protected)
    assert.equal(
      result.remove.some((item) => item.id === cache.id),
      false,
    );
  assert.equal(result.remove.length, 6);
});

test("active and unknown handoff source runs are protected even beside newer completed caches", () => {
  for (const states of fixture.handoffLifecycle) {
    const result = plan(fixture.benchmarks, fixture.states, undefined, states);
    assert.equal(
      result.remove.some((cache) => [21, 22, 23].includes(cache.id)),
      false,
    );
  }
  const registry = plan(fixture.registry, {});
  assert.deepEqual(
    registry.remove.map((cache) => cache.id),
    [41],
  );
  assert.deepEqual(
    registry.kept.map((cache) => cache.id),
    [42],
  );
});

test("handoff source metadata is read once before any deletion and API failure fails closed", async () => {
  const calls = [];
  const request = async (method, route) => {
    calls.push([method, route]);
    if (route.startsWith("/actions/caches?"))
      return { total_count: fixture.benchmarks.length, actions_caches: fixture.benchmarks };
    if (route === "/pulls/3328") return { state: "open" };
    if (route.startsWith("/actions/runs/")) return fixture.sourceRuns[route.split("/").at(-1)];
    return {};
  };
  const result = await retain(request, true);
  assert.deepEqual(
    result.remove.map((cache) => cache.id),
    [21, 31],
  );
  assert.deepEqual(
    calls.filter(([method, route]) => route.startsWith("/actions/runs/")),
    [
      ["GET", "/actions/runs/100"],
      ["GET", "/actions/runs/101"],
    ],
  );
  const firstDelete = calls.findIndex(([method]) => method === "DELETE");
  assert.ok(firstDelete > calls.findIndex(([, route]) => route === "/actions/runs/101"));
  const failed = [];
  await assert.rejects(
    retain(async (method, route) => {
      failed.push(method);
      if (route.startsWith("/actions/runs/")) throw new Error("source metadata unavailable");
      return request(method, route);
    }, true),
    /source metadata unavailable/,
  );
  assert.equal(failed.includes("DELETE"), false);
});

test("deleted source runs preserve their handoffs without blocking unrelated cleanup", async () => {
  for (const failure of fixture.sourceRunFailures) {
    const deleted = [];
    const request = async (method, route) => {
      if (route.startsWith("/actions/caches?"))
        return { total_count: fixture.benchmarks.length, actions_caches: fixture.benchmarks };
      if (route === "/pulls/3328") return { state: "open" };
      if (route === "/actions/runs/100")
        throw Object.assign(new Error(failure.message), { status: failure.status });
      if (route === "/actions/runs/101") return fixture.sourceRuns[101];
      if (method === "DELETE") deleted.push(Number(route.split("/").at(-1)));
      return {};
    };
    if (failure.removals) {
      const result = await retain(request, true);
      assert.deepEqual(deleted, failure.removals);
      assert.equal(
        result.remove.some((cache) => cache.id === 21),
        false,
      );
    } else {
      await assert.rejects(retain(request, true), {
        message: failure.message,
        status: failure.status,
      });
      assert.deepEqual(deleted, []);
    }
  }
  const missing = fixture.sourceRunFailures[0];
  await assert.rejects(
    retain(async () => {
      throw Object.assign(new Error(missing.message), { status: missing.status });
    }, true),
    { status: 404 },
  );
});

test("pnpm keeps the largest compatible main snapshot with deterministic date and ID ties", () => {
  const versions = JSON.parse(
    readFileSync(path.join(root, "test-cases/cache-retention/pnpm-versions.json"), "utf8"),
  );
  const result = plan([...versions, ...fixture.versions], fixture.states);
  assert.deepEqual(
    result.remove.map((cache) => cache.id),
    [1, 4, 51, 52, 53, 54, 59],
  );
  assert.ok(result.kept.some((cache) => cache.id === 55));
  assert.ok(result.kept.some((cache) => cache.id === 56));
  for (const id of [57, 58, 60])
    assert.equal(
      result.remove.some((cache) => cache.id === id),
      false,
    );
  assert.deepEqual(
    plan([...versions].reverse(), fixture.states).remove.map((cache) => cache.id),
    [51, 52, 53, 54, 59],
  );
});

test("budget eviction includes the retired macOS harness in workspace access order", () => {
  const versions = JSON.parse(
    readFileSync(path.join(root, "test-cases/cache-retention/workspace-budget.json"), "utf8"),
  );
  const below = plan(versions.slice(0, 3), fixture.states);
  assert.deepEqual(below.remove, []);
  assert.deepEqual(plan(versions.slice(0, 3), fixture.states, below.after).remove, []);
  const result = plan(versions, fixture.states);
  assert.deepEqual(
    result.remove.map((cache) => [cache.id, cache.reason]),
    [
      [73, "budget-workspace"],
      [77, "superseded native-test-harness-workspace-v2-aarch64-apple-darwin"],
      [78, "budget-workspace"],
      [79, "budget-workspace"],
    ],
  );
  assert.equal(result.after, 7 * 1024 ** 3);
  assert.equal(result.withinBudget, true);
  const keptIds = result.kept.map((cache) => cache.id);
  assert.deepEqual(keptIds, [71, 76]);
  assert.deepEqual(plan([...versions].reverse(), fixture.states).remove, result.remove);
  const excess = plan(versions, fixture.states, 4 * 1024 ** 3);
  assert.deepEqual(
    excess.remove.map((cache) => cache.id),
    [71, 73, 77, 78, 79],
  );
  assert.equal(excess.after, 5 * 1024 ** 3);
  assert.equal(excess.withinBudget, false);
  assert.match(summary(excess), /Budget remains exceeded/);
  assert.match(summary(excess), /4 budget-workspace evictions/);
  const active = plan([...versions, ...fixture.benchmarks], fixture.states, 0);
  assert.ok(!active.remove.some((cache) => [21, 22, 23].includes(cache.id)));
});

test("retired standalone library caches are removed beside current platform dependency generations", () => {
  const caches = retiredStandaloneMacos;
  const result = plan(caches, {});
  assert.deepEqual(
    result.kept.map(({ id }) => id),
    [95, 97],
  );
  assert.deepEqual(
    result.remove.map(({ id, reason }) => [id, reason]),
    [
      [90, "retired producer cache generation"],
      [91, "retired producer cache generation"],
      [92, "retired producer cache generation"],
      [93, "retired producer cache generation"],
      [94, "superseded dependencies:native-rust-tests-macos"],
      [96, "superseded dependencies:native-rust-tests-windows"],
    ],
  );
  assert.ok(
    plan(caches, {}, 0).remove.some(({ id, reason }) => id === 95 && reason === "budget-workspace"),
  );
});

test("release caches and superseded populated pnpm lockfiles are pruned per target and runtime", () => {
  const entries = JSON.parse(
    readFileSync(
      path.join(root, "test-cases/cache-retention/release-and-pnpm-lockfiles.json"),
      "utf8",
    ),
  );
  const result = plan(entries, fixture.states);
  assert.deepEqual(
    result.remove.map((cache) => cache.id),
    [201, 203, 205, 209],
  );
  assert.deepEqual(
    result.kept.map((cache) => cache.id).sort((a, b) => a - b),
    [202, 204, 206, 207, 208, 210],
  );
  assert.equal(
    result.remove.some((cache) => cache.id === 211),
    false,
  );
  assert.deepEqual(plan([...entries].reverse(), fixture.states).remove, result.remove);
});

test("prefers the trimmed coverage generation and still enforces the workspace budget", () => {
  const caches = coverageWorkspaceGenerations;
  assert.deepEqual(
    plan(caches, {}).kept.map(({ id }) => id),
    [112],
  );
  assert.deepEqual(
    plan(caches, {}).remove.map(({ id }) => id),
    [111],
  );
  assert.deepEqual(
    plan(caches, {}, 0).remove.map(({ id }) => id),
    [111, 112],
  );
});

test("budget pressure evicts by queue minutes saved per GiB, never one platform first", () => {
  const caches = criticalPathBudget;
  const gib = 1024 ** 3;
  const ids = (budget) =>
    plan(caches, {}, budget * gib)
      .remove.map(({ id }) => id)
      .sort((a, b) => a - b);
  assert.deepEqual(ids(3.6), []);
  assert.deepEqual(ids(3), [13]);
  assert.deepEqual(ids(2.5), [13, 14]);
  assert.deepEqual(ids(1.5), [13, 14, 15]);
  assert.deepEqual(ids(0.5), [12, 13, 14, 15]);
  assert.deepEqual(ids(0), [12, 13, 14, 15]);
});

test("orphaned coverage library executables follow their workspace out of the cache", () => {
  const caches = orphanCoverageExecutables;
  const result = plan(caches, {});
  assert.deepEqual(
    result.remove.map(({ id, reason }) => [id, reason]),
    [
      [1, "superseded coverage-workspace-Linux-X64"],
      [2, "orphaned coverage library executable"],
      [5, "orphaned coverage library executable"],
    ],
  );
  assert.deepEqual(
    result.kept.map(({ id }) => id),
    [3, 4],
  );
  const evicted = plan(caches, {}, 0.5 * 1024 ** 3).remove.map(({ id }) => id);
  assert.deepEqual(evicted, [1, 2, 3, 4, 5]);
});

test("a newer executable for a superseded workspace does not displace the retained companion", () => {
  const caches = supersededWorkspaceExecutable;
  const result = plan(caches, {});
  assert.deepEqual(
    result.remove.map(({ id }) => id),
    [21, 22],
  );
  assert.deepEqual(
    result.kept.map(({ id }) => id),
    [23, 24],
  );
});

test("unused linux-runtime-v1 variants age out while active shared and release-check families stay", () => {
  const caches = unusedLinuxRuntimeVariants;
  const supersededRelease = {
    ...caches[3],
    id: 35,
    key: "v0-rust-rust-quality-release-check-v1-Linux-x64-f61c7015-00000000",
    created_at: "2026-12-03T05:50:00Z",
    last_accessed_at: "2026-12-03T05:50:00Z",
  };
  const result = plan([...caches, supersededRelease], {});
  assert.deepEqual(
    result.remove.map(({ id, reason }) => [id, reason]),
    [
      [31, "unused linux-runtime-v1 dependency variant"],
      [32, "unused linux-runtime-v1 dependency variant"],
      [35, "superseded dependencies:rust-quality-release-check-v1:Linux-x64:f61c7015"],
    ],
  );
  assert.deepEqual(
    result.kept.map(({ id }) => id).sort((a, b) => a - b),
    [33, 34],
  );
  const olderRelease = { ...caches[3], last_accessed_at: "2026-12-02T09:00:00Z" };
  assert.deepEqual(plan([caches[2], olderRelease], {}).remove, []);
});

test("consumer-check dependencies deduplicate and its retired workspace caches are deleted", () => {
  const caches = criticalPathBudget;
  const consumerDepOld = {
    id: 41,
    key: "v0-rust-consumer-check-v1-Linux-x64-12345678-00000000",
    ref: "refs/heads/main",
    size_in_bytes: 300 * 1024 ** 2,
    created_at: "2026-12-04T07:00:00Z",
    last_accessed_at: "2026-12-04T07:00:00Z",
  };
  const consumerDepCurrent = {
    ...consumerDepOld,
    id: 42,
    key: "v0-rust-consumer-check-v1-Linux-x64-12345678-4b0261ab",
    created_at: "2026-12-04T08:00:00Z",
    last_accessed_at: "2026-12-04T08:00:00Z",
  };
  const linuxShared = {
    ...consumerDepCurrent,
    id: 43,
    key: "v0-rust-linux-runtime-v1-Linux-x64-12345678-4b0261ab",
  };
  const consumerWsOld = {
    id: 44,
    key: "consumer-check-workspace-v1-2026112520dd--D warnings-release-thin-16-cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc-1111111111111111111111111111111111111111111111111111111111111111",
    ref: "refs/heads/main",
    size_in_bytes: 400 * 1024 ** 2,
    created_at: "2026-12-04T07:00:00Z",
    last_accessed_at: "2026-12-04T07:00:00Z",
  };
  const consumerWsCurrent = {
    ...consumerWsOld,
    id: 45,
    key: "consumer-check-workspace-v1-2026112520dd--D warnings-release-thin-16-cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc-2222222222222222222222222222222222222222222222222222222222222222",
    created_at: "2026-12-04T08:00:00Z",
    last_accessed_at: "2026-12-01T01:30:00Z",
  };
  const dedup = plan(
    [consumerDepOld, consumerDepCurrent, linuxShared, consumerWsOld, consumerWsCurrent],
    {},
  );
  assert.deepEqual(
    dedup.remove.map(({ id, reason }) => [id, reason]),
    [
      [41, "superseded dependencies:consumer-check-v1:Linux-x64:12345678"],
      [44, "retired producer cache generation"],
      [45, "retired producer cache generation"],
    ],
  );
  assert.deepEqual(
    dedup.kept.map(({ id }) => id).sort((a, b) => a - b),
    [42, 43],
  );
});

test("a workspace cache is deleted only once its replacement is listed", () => {
  for (const prefix of [
    "linux-runtime-workspace-v2-cli-",
    "merge-queue-workspace-v2-Linux-X64-",
    "coverage-workspace-v3-Linux-X64-",
    "native-runtime-workspace-v2-aarch64-apple-darwin-",
    "native-runtime-workspace-v2-x86_64-pc-windows-msvc-",
  ]) {
    const previous = {
      id: 1,
      key: `${prefix}old`,
      ref: "refs/heads/main",
      size_in_bytes: 1024 ** 3,
      created_at: "2026-12-24T07:00:00Z",
      last_accessed_at: "2026-12-24T07:00:00Z",
    };
    const saved = { ...previous, id: 2, key: `${prefix}new`, created_at: "2026-12-24T08:00:00Z" };
    assert.deepEqual(plan([previous], {}).remove, [], prefix);
    assert.deepEqual(
      plan([previous, saved], {}).remove.map(({ id }) => id),
      [1],
      prefix,
    );
  }
});

test("main validates CLI flags, required env vars, and trusted event provenance", async () => {
  await assert.rejects(() => main({}, ["--invalid"]), /Usage: cache-retention\.mts/);
  await assert.rejects(() => main({}, []), /GITHUB_REPOSITORY and GH_TOKEN are required/);
  const eventPath = path.join(tmpdir(), `cache-retention-untrusted-${process.pid}.json`);
  writeFileSync(eventPath, JSON.stringify({}), "utf8");
  try {
    await assert.rejects(
      () =>
        main(
          {
            GITHUB_REPOSITORY: "jongleberry/no-mistakes",
            GH_TOKEN: "tok",
            GITHUB_EVENT_PATH: eventPath,
            GITHUB_EVENT_NAME: "pull_request",
            GITHUB_REF: "refs/pull/1/merge",
          },
          [],
        ),
      /requires a trusted main workflow/,
    );
    const origFetch = globalThis.fetch;
    globalThis.fetch = async () => ({
      ok: true,
      status: 200,
      json: async () => ({ total_count: 0, actions_caches: [] }),
    });
    try {
      await main(
        {
          GITHUB_REPOSITORY: "jongleberry/no-mistakes",
          GH_TOKEN: "tok",
          GITHUB_EVENT_PATH: eventPath,
          GITHUB_EVENT_NAME: "workflow_dispatch",
          GITHUB_REF: "refs/heads/main",
        },
        [],
      );
    } finally {
      globalThis.fetch = origFetch;
    }
  } finally {
    rmSync(eventPath, { force: true });
  }
});

test("merge-queue-workspace-v2 supersedes v1, deduplicates versions, and ranks above macOS", () => {
  const gib = 1024 ** 3;
  const mqBase = {
    id: 500,
    ref: "refs/heads/main",
    created_at: "2026-01-01T00:00:00Z",
    last_accessed_at: "2026-01-01T01:00:00Z",
    size_in_bytes: gib,
  };
  const mqV1 = {
    ...mqBase,
    id: 500,
    key: "merge-queue-workspace-v1-Linux-X64-legacy",
    created_at: "2025-12-30T00:00:00Z",
    last_accessed_at: "2026-01-03T00:00:00Z",
  };
  const mqOlder = {
    ...mqBase,
    id: 501,
    key: "merge-queue-workspace-v2-Linux-X64-old",
    created_at: "2025-12-31T00:00:00Z",
  };
  const mqCurrent = {
    ...mqBase,
    id: 502,
    key: "merge-queue-workspace-v2-Linux-X64-current",
    last_accessed_at: "2026-01-02T00:00:00Z",
  };
  const macosWs = {
    ...mqBase,
    id: 503,
    key: "native-runtime-workspace-v2-aarch64-apple-darwin-current",
    last_accessed_at: "2026-01-03T00:00:00Z",
  };
  const dedup = plan([mqV1, mqOlder, mqCurrent], {});
  assert.deepEqual(
    dedup.remove.map(({ id, reason }) => [id, reason]),
    [
      [500, "superseded merge-queue-workspace-Linux-X64"],
      [501, "superseded merge-queue-workspace-Linux-X64"],
    ],
  );
  // Over the 1 GiB budget, rank-3 macOS evicts before rank-4 merge-queue-workspace-v2 even with newer access.
  const evicted = plan([mqCurrent, macosWs], {}, gib).remove.map(({ id }) => id);
  assert.deepEqual(evicted, [503]);
});

test("rust-quality-validation-v1 stays active without aliasing linux-runtime-v1", () => {
  const caches = unusedLinuxRuntimeVariants;
  const oldValidation = {
    ...caches[3],
    id: 36,
    key: "v0-rust-rust-quality-validation-v1-Linux-x64-f61c7015-00000000",
    created_at: "2026-12-03T05:50:00Z",
    last_accessed_at: "2026-12-03T05:50:00Z",
  };
  const currentValidation = {
    ...caches[3],
    id: 37,
    key: "v0-rust-rust-quality-validation-v1-Linux-x64-f61c7015-11111111",
    created_at: "2026-12-04T05:50:00Z",
    last_accessed_at: "2026-12-04T05:50:00Z",
  };
  const result = plan([caches[2], oldValidation, currentValidation], {});
  assert.deepEqual(
    result.remove.map(({ id, reason }) => [id, reason]),
    [[36, "superseded dependencies:rust-quality-validation-v1:Linux-x64:f61c7015"]],
  );
  assert.deepEqual(
    result.kept.map(({ id }) => id).sort((a, b) => a - b),
    [33, 37],
  );
});

test("the least recently used open PR coverage seed goes before an older main workspace", () => {
  const result = plan(seeds.caches, seeds.states, 400);
  assert.deepEqual(
    result.remove.map(({ id }) => id),
    [3],
  );
  assert.equal(result.after, 400);
  assert.deepEqual(plan(seeds.caches, seeds.states, 500).remove, []);
});

test("main follows PR seeds while unrelated PR and branch caches stay protected", () => {
  const result = plan(seeds.caches, seeds.states, 100);
  assert.deepEqual(
    result.remove.map(({ id }) => id),
    [1, 2, 3],
  );
  assert.equal(result.after, 200);
  assert.equal(result.withinBudget, false);
});

test("CodeQL overlay base databases keep the newest per language on main and evict before Rust workspaces", () => {
  const jsEntries = audit8843.actions_caches.filter((cache) =>
    cache.key.startsWith("codeql-overlay-base-database-"),
  );
  assert.equal(jsEntries.length, 5);
  const pythonEntry = {
    id: 9001,
    ref: "refs/heads/main",
    key: "codeql-overlay-base-database-2-c801913f1ee29663-python-2.27.7-15eb98ce90f5bc550f5dfaf685cb207721334843-51834415190-1",
    size_in_bytes: 200 * 1024 ** 2,
    created_at: "2026-12-25T19:30:00Z",
    last_accessed_at: "2026-12-25T20:05:00Z",
  };
  const linuxWs = {
    id: 9002,
    ref: "refs/heads/main",
    key: "linux-runtime-workspace-v2-cli-202612224fe8--D warnings-current",
    size_in_bytes: 500 * 1024 ** 2,
    created_at: "2026-12-25T19:00:00Z",
    last_accessed_at: "2026-12-25T19:00:00Z",
  };
  const dedup = plan([...jsEntries, pythonEntry, linuxWs], {});
  assert.deepEqual(
    dedup.remove.map(({ id, reason }) => [id, reason]),
    [
      [12754897006, "superseded codeql-overlay-base-database:javascript"],
      [12754918464, "superseded codeql-overlay-base-database:javascript"],
      [12754934623, "superseded codeql-overlay-base-database:javascript"],
      [12755011871, "superseded codeql-overlay-base-database:javascript"],
    ],
  );
  assert.deepEqual(
    dedup.kept.map(({ id }) => id).sort((a, b) => a - b),
    [9001, 9002, 12755097381],
  );
  // Even with newer access timestamps, both CodeQL databases evict before linux-runtime-workspace-v2.
  const pressured = plan([...jsEntries, pythonEntry, linuxWs], {}, 600 * 1024 ** 2);
  assert.equal(
    pressured.remove.some(({ id }) => id === linuxWs.id),
    false,
  );
  assert.deepEqual(
    pressured.remove
      .filter(({ reason }) => reason === "budget-workspace")
      .map(({ id }) => id)
      .sort((a, b) => a - b),
    [9001, 12755097381],
  );
});

test("merge-queue caches for closed pull requests are removed while open ones stay", async () => {
  const queueEntries = audit8843.actions_caches.filter((cache) =>
    cache.ref.startsWith("refs/heads/gh-readonly-queue/main/pr-"),
  );
  const prMergeCopy = {
    id: 9100,
    ref: "refs/pull/9061/merge",
    key: "bun-++M5JkKKwtfJyYMQ59pcS3IPcM8=",
    size_in_bytes: 78133116,
    created_at: "2026-12-25T19:55:00Z",
    last_accessed_at: "2026-12-25T19:55:00Z",
  };
  const caches = [...queueEntries, prMergeCopy];
  const calls = [];
  const result = await retain(async (method, route) => {
    calls.push([method, route]);
    if (route.startsWith("/actions/caches?")) return { total_count: caches.length, actions_caches: caches };
    if (route.startsWith("/pulls/")) return { state: audit8843.states[route.split("/").pop()] };
    return {};
  }, true);
  assert.deepEqual(
    calls.filter(([method, route]) => method === "GET" && route.startsWith("/pulls/")),
    [
      ["GET", "/pulls/9061"],
      ["GET", "/pulls/9251"],
    ],
  );
  assert.deepEqual(
    result.remove.map(({ id, reason }) => [id, reason]),
    [
      [9100, "closed pull request 9061"],
      [12755998736, "closed pull request 9061"],
      [12755999349, "closed pull request 9061"],
      [12756031340, "closed pull request 9061"],
    ],
  );
  assert.equal(
    result.remove.some(({ id }) => id === 12756029076),
    false,
  );
  const firstDelete = calls.findIndex(([method]) => method === "DELETE");
  const lastGet = calls.map(([method]) => method).lastIndexOf("GET");
  assert.ok(lastGet < firstDelete);
});

test("shortened 2026-12-25 audit reaches 8 GiB with zero workspace evictions and ranks coverage above macOS", () => {
  const result = plan(audit8843.actions_caches, audit8843.states);
  assert.equal(result.withinBudget, true, summary(result));
  assert.equal(result.remove.filter(({ reason }) => reason === "budget-workspace").length, 0);
  assert.deepEqual(
    result.remove.map(({ id, reason }) => [id, reason]),
    [
      [12754897006, "superseded codeql-overlay-base-database:javascript"],
      [12754918464, "superseded codeql-overlay-base-database:javascript"],
      [12754934623, "superseded codeql-overlay-base-database:javascript"],
      [12755011871, "superseded codeql-overlay-base-database:javascript"],
      [12755998736, "closed pull request 9061"],
      [12755999349, "closed pull request 9061"],
      [12756031340, "closed pull request 9061"],
    ],
  );
  for (const keptId of [
    12755097381, // newest CodeQL JS overlay base
    12755127267, // macOS native workspace
    12755292511, // coverage workspace
    12755294339, // coverage executable
    12756029076, // open PR 9251 merge-queue entry
  ]) {
    assert.equal(
      result.remove.some(({ id }) => id === keptId),
      false,
      `expected cache ${keptId} to be retained`,
    );
  }
  const budgetIds = (budget) =>
    plan(audit8843.actions_caches, audit8843.states, budget)
      .remove.filter(({ reason }) => reason === "budget-workspace")
      .map(({ id }) => id);
  // 4.93 GiB after dedup: CodeQL (0.76 GiB) goes first, leaving macOS and coverage.
  assert.deepEqual(budgetIds(4.5 * 1024 ** 3), [12755097381]);
  // Tighter budget (3.1 GiB) evicts macOS (12755127267 + 12754896070) before coverage (12755292511 + 12755294339).
  assert.deepEqual(budgetIds(3.1 * 1024 ** 3), [12754896070, 12755097381, 12755127267]);
  const zero = budgetIds(0);
  assert.ok(zero.includes(12755292511) && zero.includes(12755294339));
});

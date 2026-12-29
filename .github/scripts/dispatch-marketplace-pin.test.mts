import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import {
  DEFAULT_TARGET_REPO,
  EVENT_TYPE,
  PLUGIN_NAME,
  SOURCE_REPO,
  main,
  parseArgs,
  planMarketplaceDispatch,
  readNpmLatest,
  sendRepositoryDispatch,
  verifyPluginManifests,
} from "./dispatch-marketplace-pin.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = path.resolve(import.meta.dirname, "../..");
const fixturesRoot = path.join(import.meta.dirname, "fixtures", "marketplace-pin");
const validFixture = path.join(fixturesRoot, "valid");
const sampleSha = "0123456789abcdef0123456789abcdef01234567";

test("planMarketplaceDispatch dispatches for newer or matching stable release", () => {
  const plan = planMarketplaceDispatch({
    version: "1.2.3",
    releaseSha: sampleSha,
    latestVersion: "1.2.2",
    repoRoot: validFixture,
  });
  assert.deepEqual(plan, {
    action: "dispatch",
    targetRepo: DEFAULT_TARGET_REPO,
    payload: {
      event_type: EVENT_TYPE,
      client_payload: {
        plugin: PLUGIN_NAME,
        repository: SOURCE_REPO,
        version: "1.2.3",
        tag: "v1.2.3",
        sha: sampleSha,
      },
    },
  });

  const firstRelease = planMarketplaceDispatch({
    version: "1.2.3",
    releaseSha: sampleSha,
    latestVersion: null,
    repoRoot: validFixture,
  });
  assert.equal(firstRelease.action, "dispatch");
});

test("planMarketplaceDispatch skips backfill and prerelease versions", () => {
  const backfill = planMarketplaceDispatch({
    version: "1.2.3",
    releaseSha: sampleSha,
    latestVersion: "1.3.0",
    repoRoot: validFixture,
  });
  assert.equal(backfill.action, "skip");
  assert.match(backfill.reason, /1\.3\.0/);

  const prerelease = planMarketplaceDispatch({
    version: "1.2.3-rc.1",
    releaseSha: sampleSha,
    latestVersion: "1.2.2",
    repoRoot: path.join(fixturesRoot, "prerelease"),
  });
  assert.equal(prerelease.action, "skip");
  assert.match(prerelease.reason, /1\.2\.3-rc\.1/);
});

test("verifyPluginManifests rejects version mismatch, wrong name, and missing manifest", () => {
  assert.throws(
    () => verifyPluginManifests(path.join(fixturesRoot, "version-mismatch"), "1.2.3"),
    /has version "1\.2\.2", expected "1\.2\.3"/,
  );
  assert.throws(
    () => verifyPluginManifests(path.join(fixturesRoot, "wrong-name"), "1.2.3"),
    /names plugin "other-plugin", expected "no-mistakes"/,
  );
  assert.throws(
    () => verifyPluginManifests(path.join(fixturesRoot, "missing-codex"), "1.2.3"),
    /ENOENT/,
  );
});

test("planMarketplaceDispatch validates version, SHA, and targetRepo", () => {
  assert.throws(
    () =>
      planMarketplaceDispatch({
        version: "v1.2.3",
        releaseSha: sampleSha,
        latestVersion: "1.2.2",
        repoRoot: validFixture,
      }),
    /strict SemVer/,
  );
  assert.throws(
    () =>
      planMarketplaceDispatch({
        version: "1.2.3",
        releaseSha: "short",
        latestVersion: "1.2.2",
        repoRoot: validFixture,
      }),
    /40-character commit SHA/,
  );
  assert.throws(
    () =>
      planMarketplaceDispatch({
        version: "1.2.3",
        releaseSha: sampleSha,
        latestVersion: "1.2.2",
        repoRoot: validFixture,
        targetRepo: "not-a-slug",
      }),
    /owner\/repo/,
  );
});

test("sendRepositoryDispatch sends expected request and retries transient failures", async () => {
  const calls = [];
  const sleeps = [];
  const payload = { event_type: EVENT_TYPE, client_payload: { version: "1.2.3" } };

  const result = await sendRepositoryDispatch({
    targetRepo: DEFAULT_TARGET_REPO,
    payload,
    token: "test-token",
    fetchImpl: async (url, init) => {
      calls.push({ url, init });
      return { ok: true, status: 204, text: async () => "" };
    },
    sleep: async (ms) => sleeps.push(ms),
  });
  assert.deepEqual(result, { status: 204 });
  assert.equal(calls.length, 1);
  assert.equal(calls[0].url, `https://api.github.com/repos/${DEFAULT_TARGET_REPO}/dispatches`);
  assert.equal(calls[0].init.method, "POST");
  assert.equal(calls[0].init.headers.Authorization, "Bearer test-token");
  assert.equal(calls[0].init.headers.Accept, "application/vnd.github+json");
  assert.deepEqual(JSON.parse(calls[0].init.body), payload);

  let attempt = 0;
  const retried = await sendRepositoryDispatch({
    targetRepo: DEFAULT_TARGET_REPO,
    payload,
    token: "test-token",
    fetchImpl: async () => {
      attempt++;
      if (attempt === 1) return { ok: false, status: 503, text: async () => "unavailable" };
      return { ok: true, status: 204, text: async () => "" };
    },
    sleep: async (ms) => sleeps.push(ms),
  });
  assert.deepEqual(retried, { status: 204 });
  assert.equal(attempt, 2);
  assert.deepEqual(sleeps, [1000]);
});

test("sendRepositoryDispatch fails fast on 403 and after retries on network error or 5xx", async () => {
  const payload = { event_type: EVENT_TYPE, client_payload: { version: "1.2.3" } };
  await assert.rejects(
    () => sendRepositoryDispatch({ targetRepo: DEFAULT_TARGET_REPO, payload, token: "" }),
    /Missing marketplace dispatch token/,
  );

  let forbiddenCalls = 0;
  await assert.rejects(
    () =>
      sendRepositoryDispatch({
        targetRepo: DEFAULT_TARGET_REPO,
        payload,
        token: "test-token",
        fetchImpl: async () => {
          forbiddenCalls++;
          return { ok: false, status: 403, text: async () => "forbidden" };
        },
      }),
    /HTTP 403.*jongleberry\/ratchet-stack.*Contents: write/,
  );
  assert.equal(forbiddenCalls, 1);

  let networkCalls = 0;
  await assert.rejects(
    () =>
      sendRepositoryDispatch({
        targetRepo: DEFAULT_TARGET_REPO,
        payload,
        token: "test-token",
        fetchImpl: async () => {
          networkCalls++;
          throw new TypeError("network down");
        },
        sleep: async () => {},
      }),
    /Failed to dispatch.*network down/,
  );
  assert.equal(networkCalls, 3);

  let serverCalls = 0;
  await assert.rejects(
    () =>
      sendRepositoryDispatch({
        targetRepo: DEFAULT_TARGET_REPO,
        payload,
        token: "test-token",
        fetchImpl: async () => {
          serverCalls++;
          return { ok: false, status: 502, text: async () => "bad gateway" };
        },
        sleep: async () => {},
      }),
    /HTTP 502.*after 3 attempts/,
  );
  assert.equal(serverCalls, 3);
});

test("readNpmLatest parses JSON string and throws on error", () => {
  assert.equal(
    readNpmLatest(() => ({ status: 0, stdout: '"1.2.2"\n', stderr: "" })),
    "1.2.2",
  );
  assert.equal(
    readNpmLatest(() => ({ status: 0, stdout: "   ", stderr: "" })),
    null,
  );
  assert.throws(
    () => readNpmLatest(() => ({ status: 1, stdout: "", stderr: "registry error" })),
    /registry error/,
  );
});

test("parseArgs and main handle dry-run, skip, dispatch, and unknown args", async () => {
  assert.throws(() => parseArgs(["--unknown"], {}), /Unknown argument/);

  const logs = [];
  const dispatched = [];
  await main(
    ["--version", "1.2.3", "--sha", sampleSha, "--repo-root", validFixture],
    { MARKETPLACE_DISPATCH_TOKEN: "tok" },
    {
      readLatest: () => "1.2.2",
      sendDispatch: async (req) => dispatched.push(req),
      log: (line) => logs.push(line),
    },
  );
  assert.equal(dispatched.length, 1);
  assert.match(logs[0], /Dispatched no-mistakes-plugin-release/);

  const skipLogs = [];
  await main(
    ["--version", "1.2.3", "--sha", sampleSha, "--repo-root", validFixture, "--latest", "1.3.0"],
    {},
    {
      sendDispatch: async () => {
        throw new Error("should not dispatch");
      },
      log: (line) => skipLogs.push(line),
    },
  );
  assert.match(skipLogs[0], /Skipping marketplace pin/);
});

test("CLI dry-run outputs dispatch plan and backfill skip for saved fixture", () => {
  const script = path.join(root, ".github/scripts/dispatch-marketplace-pin.mts");
  const dispatchOut = execFileSync(
    "node",
    [
      script,
      "--dry-run",
      "--repo-root",
      validFixture,
      "--version",
      "1.2.3",
      "--sha",
      sampleSha,
      "--latest",
      "1.2.2",
    ],
    { encoding: "utf8" },
  );
  const parsed = JSON.parse(dispatchOut);
  assert.equal(parsed.action, "dispatch");
  assert.equal(parsed.targetRepo, DEFAULT_TARGET_REPO);
  assert.equal(parsed.payload.event_type, EVENT_TYPE);

  const skipOut = execFileSync(
    "node",
    [
      script,
      "--dry-run",
      "--repo-root",
      validFixture,
      "--version",
      "1.2.3",
      "--sha",
      sampleSha,
      "--latest",
      "1.3.0",
    ],
    { encoding: "utf8" },
  );
  assert.match(skipOut, /Skipping marketplace pin/);
});

test("release workflow wires pin-marketplace-plugin cleanly into the Rust channel", () => {
  const { jobs } = readWorkflow(path.join(root, ".github/workflows/release.yml"));
  const pin = jobs["pin-marketplace-plugin"];
  assert.ok(pin, "pin-marketplace-plugin job exists");
  assert.deepEqual(
    new Set(pin.needs),
    new Set([
      "prepare",
      "verify-npm-root-linux-x64",
      "verify-npm-root-linux-arm",
      "verify-npm-root-windows",
      "verify-npm-root-darwin",
      "publish-github-release",
    ]),
  );
  assert.equal(pin["runs-on"], "ubuntu-slim");
  assert.deepEqual(pin.permissions, {});
  assert.ok(Number.isInteger(pin["timeout-minutes"]));
  for (const step of pin.steps) {
    assert.ok(Number.isInteger(step["timeout-minutes"]), `step timeout: ${step.name}`);
    if (step.uses?.startsWith("actions/checkout@")) {
      assert.equal(step.with["persist-credentials"], false, step.name);
    }
  }
  const tokenStep = pin.steps.find((step) => step.id === "marketplace-token");
  assert.match(tokenStep.uses, /^actions\/create-github-app-token@[a-f0-9]{40}$/);
  assert.equal(tokenStep.with.owner, "jongleberry");
  assert.equal(tokenStep.with.repositories, "ratchet-stack");
  assert.equal(tokenStep.with["permission-contents"], "write");

  const dispatchStep = pin.steps.find((step) => step.name === "Dispatch marketplace plugin pin");
  assert.equal(
    dispatchStep.run,
    'node "$RUNNER_TEMP/publish-tools/.github/scripts/dispatch-marketplace-pin.mts"',
  );
  assert.doesNotMatch(dispatchStep.run, /\$\{\{/);
  assert.equal(dispatchStep.env.RELEASE_VERSION, "${{ needs.prepare.outputs.version }}");
  assert.equal(dispatchStep.env.RELEASE_SHA, "${{ needs.prepare.outputs.release-sha }}");
  assert.equal(
    dispatchStep.env.MARKETPLACE_DISPATCH_TOKEN,
    "${{ steps.marketplace-token.outputs.token }}",
  );

  const complete = jobs["release-complete"];
  assert.ok(complete.needs.includes("pin-marketplace-plugin"));
  const reqStep = complete.steps[0];
  assert.equal(reqStep.env.MARKETPLACE_PIN_RESULT, "${{ needs.pin-marketplace-plugin.result }}");
  assert.match(reqStep.run, /test "\$MARKETPLACE_PIN_RESULT" = success/);

  assert.ok(!jobs["publish-eslint"].needs.includes("pin-marketplace-plugin"));
});

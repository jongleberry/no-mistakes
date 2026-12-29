import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { classify, gatewayOnly } from "./lychee-gateway.mts";
import { parse } from "yaml";
import { run } from "./lychee-gateway-fixture.mts";

const root = path.resolve(import.meta.dirname, "../..");
const saved = path.join(root, "test-cases/ci/lychee-gateway");
const read = (name) => readFileSync(path.join(saved, name), "utf8");

test("only retryable gateway, dropped connection or timeout lychee reports are retried", () => {
  assert.deepEqual(classify(read("gateway.md")), { errors: 1, codes: ["502"] });
  assert.deepEqual(classify(read("crates-429.md")), { errors: 1, codes: ["429"] });
  assert.equal(gatewayOnly(read("gateway.md")), true);
  assert.equal(gatewayOnly(read("crates-429.md")), true);
  assert.equal(gatewayOnly(read("crates-429-with-404.md")), false);
  assert.equal(gatewayOnly(read("timeout-only.md")), true);
  assert.equal(gatewayOnly(read("connection-reset.md")), true);
  assert.equal(gatewayOnly(read("connection-reset-with-404.md")), false);
  assert.equal(gatewayOnly(read("unresolved-host.md")), false);
  assert.equal(gatewayOnly(read("not-found.md")), false);
  assert.equal(gatewayOnly(read("local-404.md")), false);
  assert.equal(gatewayOnly(read("timeout-with-404.md")), false);
  assert.equal(gatewayOnly(read("mixed.md")), false);
  assert.equal(gatewayOnly(read("unparsed.md")), false);
  assert.equal(gatewayOnly(read("clean.md")), false);
});

test("documentation links retry the saved checker only for gateway failures", () => {
  const workflow = parse(readFileSync(path.join(root, ".github/workflows/ci.yml"), "utf8"));
  const job = workflow.jobs["quality-source"];
  const checkout = job.steps.find((step) => step.uses?.startsWith("actions/checkout@"));
  const depth = checkout.with?.["fetch-depth"];
  assert.ok(depth === 0 || depth >= 2, "PR link scope needs the merge checkout's first parent");
  const initial = job.steps.find((step) => step.id === "links");
  const internal = job.steps.find((step) => step.id === "internal-links");
  const retry = job.steps.find((step) => step.run?.includes("lychee-gateway.mts"));
  assert.equal(
    internal.if,
    "${{ !cancelled() && steps.install-lychee.outcome == 'success' && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && steps.link-inputs.outputs.has-offline-inputs == 'true' }}",
  );
  assert.equal(internal.env.LYCHEE_FAIL_IF_EMPTY, "true");
  assert.match(internal.env.LYCHEE_ARGS, /--offline\b/);
  assert.match(
    internal.env.LYCHEE_ARGS,
    /--files-from "\$RUNNER_TEMP\/lychee-offline-inputs\.txt"/,
  );
  assert.notEqual(internal["continue-on-error"], true);
  assert.equal(initial["continue-on-error"], true);
  assert.equal(
    initial.if,
    "${{ !cancelled() && steps.install-lychee.outcome == 'success' && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && steps.link-inputs.outputs.has-inputs == 'true' }}",
  );
  assert.equal(initial.env.LYCHEE_FAIL_IF_EMPTY, "${{ github.event_name != 'pull_request' }}");
  assert.equal(initial.env.LYCHEE_ARGS, "${{ env.LYCHEE_ARGS }}");
  assert.equal(retry.if, "${{ !cancelled() && steps.links.outcome == 'failure' }}");
  assert.equal(initial.env.GITHUB_TOKEN, "${{ github.token }}");
  assert.equal(retry.env.GITHUB_TOKEN, initial.env.GITHUB_TOKEN);
  assert.notEqual(retry["continue-on-error"], true);
  assert.ok(retry["timeout-minutes"] >= 5, "retry step must allow two timeout reruns plus waits");
  assert.equal(
    job.steps.filter((step) => step.uses?.startsWith("lycheeverse/")).length,
    0,
    "both link steps run the single preinstalled binary",
  );
  assert.equal(job.env.LYCHEE_GATEWAY_WAIT, "10,20");
  const preserve = job.steps.find(
    (step) => step.name === "Preserve final documentation link report",
  );
  assert.equal(preserve.if, "${{ !cancelled() && steps.links.outcome == 'failure' }}");
  assert.match(preserve.run, /GITHUB_STEP_SUMMARY/);
  assert.match(job.env.LYCHEE_ARGS, /--files-from "\$RUNNER_TEMP\/lychee-inputs\.txt"/);
  assert.match(
    job.env.LYCHEE_ARGS,
    /--exclude-path 'docs\/performance\/2238\/39488578982\/\(README\|tables\)\\.md\$'/,
  );
  assert.doesNotMatch(job.env.LYCHEE_ARGS, /--accept\b/);
  assert.ok(workflow.jobs.quality.needs.includes("quality-source"));
  assert.ok(workflow.jobs["tests-gate"].needs.includes("quality"));
  const guide = readFileSync(path.join(root, "docs/README.md"), "utf8");
  assert.match(
    guide,
    /--exclude-path 'docs\/performance\/2238\/39488578982\/\(README\|tables\)\\.md\$'/,
  );
});

test("hash-locked arm notes keep their recorded actions url", () => {
  const dir = path.join(root, "docs/performance/2238/39488578982");
  const checksums = JSON.parse(readFileSync(path.join(dir, "checksums.json"), "utf8"));
  for (const name of ["README.md", "tables.md"]) {
    const bytes = readFileSync(path.join(dir, name));
    assert.equal(createHash("sha256").update(bytes).digest("hex"), checksums[name]);
    assert.match(bytes.toString("utf8"), /actions\/runs\/39488578982/);
  }
});

test("narrative performance notes name expired actions runs without linking them", () => {
  const notes = [
    "docs/performance/2238/shepherd-follow-up.md",
    "docs/performance/receiver-native-hosted-evidence-2012/README.md",
  ];
  for (const note of notes) {
    const text = readFileSync(path.join(root, note), "utf8");
    assert.doesNotMatch(text, /actions\/runs\//);
  }
  const followUp = readFileSync(
    path.join(root, "docs/performance/2238/shepherd-follow-up.md"),
    "utf8",
  );
  assert.match(followUp, /39495941623/);
  assert.match(followUp, /39511999832/);
  const receiver = readFileSync(
    path.join(root, "docs/performance/receiver-native-hosted-evidence-2012/README.md"),
    "utf8",
  );
  assert.match(receiver, /38654992458/);
});

test("an external timeout is retried and can pass", { skip: process.platform === "win32" }, () => {
  const result = run("timeout-only.md", {
    LYCHEE_ARGS: "--no-progress docs/unchanged.md",
    LYCHEE_GATEWAY_WAIT: "0,0",
    LYCHEE_FAKE_SUCCEED_ON: "1",
  });
  assert.equal(result.status, 0);
  assert.equal(result.count, "1");
  assert.match(result.argv, /--output \S+ --no-progress docs\/unchanged\.md/);
  assert.match(result.report, /Errors\s+\|\s+0/);
});

test(
  "a persisting external timeout still fails after bounded retries",
  { skip: process.platform === "win32" },
  () => {
    const result = run("timeout-only.md", {
      LYCHEE_ARGS: "--no-progress docs/unchanged.md",
      LYCHEE_GATEWAY_WAIT: "0,0",
      LYCHEE_FAKE_FAILURE: path.join(saved, "timeout-only.md"),
    });
    assert.equal(result.status, 1);
    assert.equal(result.count, "2");
    assert.doesNotMatch(result.output, /::warning::/);
  },
);

test(
  "a dropped connection is retried, then fails if it persists",
  { skip: process.platform === "win32" },
  () => {
    const env = { LYCHEE_ARGS: "--no-progress docs/links.md", LYCHEE_GATEWAY_WAIT: "0,0" };
    const passed = run("connection-reset.md", { ...env, LYCHEE_FAKE_SUCCEED_ON: "1" });
    assert.equal(passed.status, 0);
    assert.equal(passed.count, "1");
    const failed = run("connection-reset.md", {
      ...env,
      LYCHEE_FAKE_FAILURE: path.join(saved, "connection-reset.md"),
    });
    assert.equal(failed.status, 1);
    assert.equal(failed.count, "2");
    assert.doesNotMatch(failed.output, /::warning::/);
  },
);

test("a timeout mixed with a 404 is not retried", () => {
  const result = run("timeout-with-404.md", { LYCHEE_ARGS: "--no-progress README.md" });
  assert.equal(result.status, 2);
  assert.equal(result.count, "");
});

test("a rejected page is not checked again", () => {
  for (const report of ["not-found.md", "local-404.md"]) {
    const result = run(report, { LYCHEE_ARGS: "--no-progress README.md" });
    assert.equal(result.status, 2);
    assert.equal(result.count, "");
  }
});

test(
  "a rate-limited link is retried and can pass",
  { skip: process.platform === "win32" },
  () => {
    const result = run("crates-429.md", {
      LYCHEE_ARGS: "--no-progress README.md",
      LYCHEE_FAKE_SUCCEED_ON: "1",
    });
    assert.equal(result.status, 0);
    assert.equal(result.count, "1");
    assert.match(result.argv, /--output \S+ --no-progress README\.md/);
  },
);

test(
  "persistent rate limits warn as unknown after bounded retries",
  { skip: process.platform === "win32" },
  () => {
    const result = run("crates-429.md", {
      LYCHEE_ARGS: "--no-progress README.md",
      LYCHEE_GATEWAY_WAIT: "0,0",
      LYCHEE_FAKE_FAILURE: path.join(saved, "crates-429.md"),
    });
    assert.equal(result.status, 0);
    assert.equal(result.count, "2");
    assert.equal(result.report, read("crates-429.md"));
    assert.match(
      result.output,
      /::warning::HTTP 429 rate limits remain after bounded retries; link validity is unknown/,
    );
    assert.match(
      result.output,
      /\{"inconclusiveLinks":\[\{"status":429,"url":"https:\/\/crates\.io\/crates\/bstr"\}\]\}/,
    );
  },
);

test("a rate limit next to another error still fails", () => {
  const initial = run("crates-429-with-404.md", { LYCHEE_ARGS: "--no-progress README.md" });
  assert.equal(initial.status, 2);
  assert.equal(initial.count, "");
  assert.doesNotMatch(initial.output, /::warning::/);

  const later = run("crates-429.md", {
    LYCHEE_ARGS: "--no-progress README.md",
    LYCHEE_FAKE_FAILURE: path.join(saved, "crates-429-with-404.md"),
  });
  assert.equal(later.status, 2);
  assert.equal(later.count, "1");
  assert.doesNotMatch(later.output, /::warning::/);
});

test(
  "a gateway failure is checked again and can pass",
  { skip: process.platform === "win32" },
  () => {
    const result = run("gateway.md", {
      LYCHEE_ARGS: "--no-progress README.md",
      LYCHEE_FAKE_SUCCEED_ON: "1",
    });
    assert.equal(result.status, 0);
    assert.equal(result.count, "1");
    assert.match(result.argv, /--output \S+ --no-progress README\.md/);
    assert.match(result.report, /Errors\s+\|\s+0/);
  },
);

test("a later non-gateway result stops the retry", () => {
  const result = run("gateway.md", {
    LYCHEE_ARGS: "--no-progress README.md",
    LYCHEE_FAKE_SUCCEED_ON: "9",
    LYCHEE_FAKE_FAILURE: path.join(saved, "not-found.md"),
  });
  assert.equal(result.status, 2);
  assert.equal(result.count, "1");
});

test(
  "two gateway responses can still clear on the last attempt",
  { skip: process.platform === "win32" },
  () => {
    const result = run("gateway.md", {
      LYCHEE_ARGS: "--no-progress README.md",
      LYCHEE_GATEWAY_WAIT: "0,0",
      LYCHEE_FAKE_SUCCEED_ON: "2",
    });
    assert.equal(result.status, 0);
    assert.equal(result.count, "2");
  },
);

test(
  "a gateway report without checker arguments is not retried",
  { skip: process.platform === "win32" },
  () => {
    const result = run("gateway.md", { LYCHEE_ARGS: "" });
    assert.equal(result.status, 1);
    assert.equal(result.count, "");
  },
);

test(
  "a nested glob is not expanded by bash before lychee",
  { skip: process.platform === "win32" },
  () => {
    const pattern = path.join(saved, "nested/docs/**/*.md");
    const result = run("gateway.md", {
      LYCHEE_ARGS: `--no-progress ${pattern}`,
      LYCHEE_FAKE_SUCCEED_ON: "1",
    });
    assert.equal(result.status, 0);
    assert.equal(result.count, "1");
    assert.match(result.argv, /nested\/docs\/\*\*\/\*\.md/);
    assert.doesNotMatch(result.argv, /(?:top|mid|deep)\.md/);
  },
);

import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { parse } from "yaml";
import {
  fixture,
  gatewayFixture,
  lines,
  root,
  runChecker,
  runInstall,
} from "./lychee-install.mts";

test("CI installs one pinned Lychee before both direct link checks", () => {
  const workflow = parse(fs.readFileSync(path.join(root, ".github/workflows/ci.yml"), "utf8"));
  const job = workflow.jobs["quality-source"];
  const install = job.steps.find((step) => step.uses === "./.github/actions/install-lychee");
  assert.ok(install, "quality-source installs Lychee itself");
  assert.equal(install.id, "install-lychee");
  assert.equal(install.with.version, "v0.24.2");
  assert.equal(
    install.if,
    "${{ !cancelled() && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && (steps.link-inputs.outputs.has-inputs == 'true' || steps.link-inputs.outputs.has-offline-inputs == 'true') }}",
  );
  assert.equal(
    job.steps.filter((step) => step.uses === "./.github/actions/install-lychee").length,
    1,
    "both checks share one download",
  );
  assert.equal(
    job.steps.filter((step) => step.uses?.startsWith("lycheeverse/lychee-action@")).length,
    0,
    "the action cannot reuse a binary already on PATH, so the checks run the installed binary",
  );
  const select = job.steps.findIndex((step) => step.id === "link-inputs");
  const installIndex = job.steps.indexOf(install);
  const internal = job.steps.find((step) => step.id === "internal-links");
  const links = job.steps.find((step) => step.id === "links");
  assert.ok(select < installIndex, "install can be skipped when no input is selected");
  assert.ok(installIndex < job.steps.indexOf(internal));
  assert.ok(installIndex < job.steps.indexOf(links));
  for (const step of [internal, links]) {
    assert.match(step.run, /bash \.github\/scripts\/run-lychee\.sh/);
    assert.match(
      step.if,
      /steps\.install-lychee\.outcome == 'success'/,
      "a failed download stops before validation",
    );
  }
  assert.equal(internal.env.LYCHEE_REPORT, "lychee/internal-out.md");
  assert.equal(internal.env.LYCHEE_FAIL_IF_EMPTY, "true");
  assert.match(internal.env.LYCHEE_ARGS, /--offline\b/);
  assert.equal(links.env.LYCHEE_ARGS, "${{ env.LYCHEE_ARGS }}");
  assert.equal(links.env.LYCHEE_FAIL_IF_EMPTY, "${{ github.event_name != 'pull_request' }}");
  assert.equal(links.env.GITHUB_TOKEN, "${{ github.token }}");
  assert.equal(links["continue-on-error"], true);
  assert.equal(install["timeout-minutes"], 5, "the bounded download retries fit a short step deadline");
});

test("the pinned install table covers the workflow version with SHA-256 digests", () => {
  const installer = fs.readFileSync(path.join(root, ".github/actions/install-lychee/install.sh"), "utf8");
  for (const arch of ["x86_64", "aarch64"]) {
    const entry = installer.match(new RegExp(`v0\\.24\\.2:${arch}\\)[^;]+sha256=([a-f0-9]{64})`, "s"));
    assert.ok(entry, `${arch} has a pinned digest`);
  }
  assert.match(installer, /max_attempts=5/);
  assert.match(installer, /retry_delays=\(5 15 30 60\)/);
  assert.match(installer, /--max-time 35/);
  assert.match(installer, /Download of \$tool_version failed after \$max_attempts attempts/);
});

test("install retries a transient download failure with a short recorded wait", () => {
  const { directory, run, calls, githubPath } = runInstall({ curlFailures: 1 });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(lines(calls, "curl ").length, 2, calls);
  assert.deepEqual(lines(calls, "sleep "), ["sleep 5"]);
  assert.match(lines(calls, "curl ")[0], /--connect-timeout 10/);
  assert.match(lines(calls, "curl ")[0], /--max-time 35/);
  assert.deepEqual(lines(calls, "counts "), ["counts curl=2 checksum=1 tar=1"]);
  const binary = path.join(directory, "lychee/bin/lychee");
  fs.accessSync(binary, fs.constants.X_OK);
  assert.equal(fs.readFileSync(githubPath, "utf8").trim(), path.dirname(binary));
});

test("install retries a checksum mismatch before extracting", () => {
  const { run, calls } = runInstall({ checksumFailures: 1 });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(lines(calls, "curl ").length, 2, calls);
  assert.deepEqual(lines(calls, "counts "), ["counts curl=2 checksum=2 tar=1"]);
  assert.match(run.stderr, /SHA-256 mismatch/);
});

test("install stops after bounded attempts without extracting", () => {
  const { run, calls } = runInstall({ curlFailures: 5 });
  assert.notEqual(run.status, 0);
  assert.equal(lines(calls, "curl ").length, 5, calls);
  assert.equal(lines(calls, "tar ").length, 0, calls);
  assert.deepEqual(lines(calls, "sleep "), ["sleep 5", "sleep 15", "sleep 30", "sleep 60"]);
  assert.match(run.stderr, /Download of lychee@v0\.24\.2 failed after 5 attempts/);
});

test("install does not retry a permanent release miss", () => {
  const { run, calls } = runInstall({
    curlFailures: 1,
    curlFailureStatus: 22,
    curlHttpCode: "404",
  });
  assert.notEqual(run.status, 0);
  assert.equal(lines(calls, "curl ").length, 1, calls);
  assert.equal(lines(calls, "tar ").length, 0, calls);
  assert.match(run.stderr, /not retryable/);
});

for (const code of ["408", "429", "502", "503"]) {
  test(`install retries HTTP ${code}`, () => {
    const { run, calls } = runInstall({
      curlFailures: 1,
      curlFailureStatus: 22,
      curlHttpCode: code,
    });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(lines(calls, "curl ").length, 2, calls);
  });
}

test("the direct runner propagates a real broken-link failure once", () => {
  const result = runChecker({ reportFixture: path.join(gatewayFixture, "not-found.md") });
  assert.equal(result.run.status, 2);
  assert.equal(result.count, "1");
  assert.match(result.report, /\[404\]/);
  assert.match(result.summary, /\[404\]/);
  assert.match(result.report, /\[Full Github Actions output\]/);
  assert.match(result.argv, /--mode task --format markdown --output \S+ --no-progress README\.md/);
});

test("the direct runner preserves failIfEmpty", () => {
  const result = runChecker({
    reportFixture: path.join(fixture, "empty.md"),
    exit: "0",
    failIfEmpty: "true",
  });
  assert.equal(result.run.status, 1);
  assert.match(result.report, /No links were found/);
  assert.match(result.summary, /No links were found/);
});

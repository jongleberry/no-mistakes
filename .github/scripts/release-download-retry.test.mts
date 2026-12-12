import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { parse } from "yaml";

const workflow = parse(readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8"));

function releaseDownloadSteps() {
  const found = [];
  for (const [jobId, job] of Object.entries(workflow.jobs)) {
    (job.steps ?? []).forEach((step, index) => {
      const run = String(step.run ?? "");
      if (/gh release download/.test(run)) {
        found.push({ where: `${jobId}: ${step.name}`, job, step, index, run });
      }
    });
  }
  return found;
}

test("release downloads are authenticated, bounded, retried on transient errors, and checksum-verified", () => {
  const downloads = releaseDownloadSteps();
  assert.ok(downloads.length >= 1, "expected at least one release download");
  for (const { where, step, run } of downloads) {
    assert.match(run, /sha256sum -c/, `${where} must verify a checksum`);
    assert.ok(step["timeout-minutes"] <= 5, `${where} must keep its step timeout`);
    assert.match(run, /timeout \d+ gh release download/, `${where} must bound each attempt`);
    assert.match(run, /for attempt in 1 2;/, `${where} must retry once, two attempts in all`);
    assert.match(
      run,
      /grep -qE '[^']*release not found[^']*no assets match[^']*'/,
      `${where} must stop on a permanent error`,
    );
    assert.equal(step.env?.GH_TOKEN, "${{ github.token }}", `${where} must download authenticated`);
  }
});

test("ci.yml has no anonymous curl release download", () => {
  for (const [jobId, job] of Object.entries(workflow.jobs)) {
    for (const step of job.steps ?? []) {
      assert.doesNotMatch(
        String(step.run ?? "").replace(/\\\n\s*/g, " "),
        /\bcurl\b[^\n]*\/releases\/download\//,
        `${jobId}: ${step.name} must use authenticated gh release download`,
      );
    }
  }
});

test("the ast-grep binary is cached on its version and sha256 by a pinned action", () => {
  const install = releaseDownloadSteps().find(({ run }) => run.includes("ast-grep/ast-grep"));
  assert.ok(install, "expected the ast-grep install step");
  const sha = /([0-9a-f]{64})\s+\$zip/.exec(install.run)?.[1];
  assert.ok(sha, "install step must name the expected sha256");
  const version = /gh release download (\S+)/.exec(install.run)?.[1];
  const key = `ast-grep-zip-${version}-${sha}`;
  const actionDir = path.join(import.meta.dirname, "../actions/install-ast-grep");
  const script = readFileSync(path.join(actionDir, "install.sh"), "utf8");
  const action = parse(readFileSync(path.join(actionDir, "action.yml"), "utf8"));
  const actionRestore = action.runs.steps.find((step) =>
    step.uses?.startsWith("actions/cache/restore@"),
  );
  assert.equal(/gh release download (\S+) -R ast-grep\/ast-grep/.exec(script)?.[1], version);
  assert.equal(/^sha="([0-9a-f]{64})"$/m.exec(script)?.[1], sha);
  assert.equal(actionRestore?.with.key, key);
  const verify = install.run.indexOf("sha256sum -c");
  assert.ok(
    verify > install.run.lastIndexOf("\nfi\n"),
    "the checksum must run on cached and downloaded zips alike",
  );
  assert.ok(
    verify < install.run.indexOf("unzip"),
    "the checksum must run before the zip is extracted",
  );
  const { steps } = install.job;
  const restore = steps
    .slice(0, install.index)
    .find((step) => step.uses?.startsWith("actions/cache/restore@"));
  const save = steps
    .slice(install.index + 1)
    .find((step) => step.uses?.startsWith("actions/cache/save@"));
  assert.ok(
    restore && save,
    "a restore step must precede and a save step must follow the install step",
  );
  for (const step of [restore, save]) {
    assert.match(
      step.uses,
      /^actions\/cache\/(restore|save)@[0-9a-f]{40}$/,
      "cache actions must be pinned by SHA",
    );
    assert.equal(step.with.key, key);
    assert.match(step.with.path, /ast-grep-zip$/);
  }
  assert.equal(restore["continue-on-error"], true);
  assert.equal(
    save.if,
    `\${{ success() && github.ref == 'refs/heads/main' && steps.${restore.id}.outputs.cache-hit != 'true' }}`,
  );
});

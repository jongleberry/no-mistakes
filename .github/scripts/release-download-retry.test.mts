import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { parse } from "yaml";

const workflow = parse(readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8"));

const actionDir = path.join(import.meta.dirname, "../actions/install-ast-grep");
const script = readFileSync(path.join(actionDir, "install.sh"), "utf8");
const action = parse(readFileSync(path.join(actionDir, "action.yml"), "utf8"));
const job = workflow.jobs["ast-analysis"];
const index = job.steps.findIndex((step) => step.name === "Install ast-grep");

test("cache warming and the composite action use the same authenticated installer", () => {
  const step = job.steps[index];
  assert.equal(step.run, "bash .github/actions/install-ast-grep/install.sh");
  assert.equal(step.env.GH_TOKEN, "${{ github.token }}");
  assert.ok(step["timeout-minutes"] <= 5);
  assert.equal(action.inputs["gh-token"].default, "${{ github.token }}");
  assert.equal(action.runs.steps.at(-1).env.GH_TOKEN, "${{ inputs.gh-token }}");
  assert.match(script, /timeout 60 gh release download/);
  assert.match(script, /release not found.*no assets match/);
  assert.match(script, /max_attempts=2/);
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
  const sha = /^sha="([0-9a-f]{64})"$/m.exec(script)?.[1];
  const version = /gh release download (\S+) -R ast-grep\/ast-grep/.exec(script)?.[1];
  assert.ok(sha && version);
  const key = `ast-grep-zip-${version}-${sha}`;
  const actionRestore = action.runs.steps.find((step) =>
    step.uses?.startsWith("actions/cache/restore@"),
  );
  assert.equal(actionRestore?.with.key, key);
  const verify = script.indexOf("verify_checksum");
  const download = script.indexOf("download_verified");
  assert.ok(verify >= 0 && verify < download && download < script.indexOf("zipfile.ZipFile"));
  const { steps } = job;
  const restore = steps
    .slice(0, index)
    .find((step) => step.uses?.startsWith("actions/cache/restore@"));
  const save = steps
    .slice(index + 1)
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

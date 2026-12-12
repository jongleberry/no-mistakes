import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";

const root = path.resolve(import.meta.dirname, "../..");
const workflow = readWorkflow(path.join(root, ".github/workflows/release.yml"));
const steps = workflow.jobs["validate-packages"].steps;
const guard = steps.find((step) => step.name === "Check Cargo archive contents and size");

function validate(directory, version) {
  return spawnSync("bash", ["-eu", "-c", guard.run], {
    cwd: path.join(root, "fixtures/cargo-package-contents", directory),
    env: { ...process.env, RESUME_VERSION: version },
    encoding: "utf8",
  });
}

test("a workflow guard fix applies even when the prepared guard rejects the package", () => {
  const result = validate("prepared", "1.2.3");
  assert.equal(result.status, 0, result.stderr);
  const checkout = steps.find((step) => step.with?.path === "archive-tools");
  assert.equal(checkout.with.ref, "${{ github.workflow_sha }}");
  assert.equal(checkout.with["persist-credentials"], false);
  const dryRun = steps.findIndex((step) => step.run?.startsWith("cargo publish --dry-run"));
  assert.ok(dryRun >= 0 && dryRun < steps.indexOf(checkout));
  assert.ok(steps.indexOf(checkout) < steps.indexOf(guard));
});

test("only a resumed release may lack the prepared archive policy", () => {
  assert.equal(validate(".", "1.2.3").status, 0);
  assert.notEqual(validate(".", "").status, 0);
});

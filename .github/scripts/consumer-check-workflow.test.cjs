const assert = require("node:assert/strict");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const workflow = readWorkflow(path.join(__dirname, "../workflows/consumer-check.yml"));
const jobs = Object.entries(workflow.jobs);

test("every job and step has a timeout, and every action is pinned by full SHA", () => {
  assert.deepEqual(workflow.permissions, { contents: "read" });
  for (const [name, job] of jobs) {
    assert.ok(job["timeout-minutes"], `${name} needs timeout-minutes`);
    assert.equal(job.permissions, undefined, `${name} must inherit contents: read`);
    for (const step of job.steps) {
      assert.ok(step["timeout-minutes"], `${name}: ${step.name} needs timeout-minutes`);
      if (step.uses) assert.match(step.uses, /@[0-9a-f]{40}$/, `${name}: ${step.name} must pin by SHA`);
    }
  }
});

test("the plugin job runs per consumer and skips when no config loads the plugin", () => {
  const plugin = workflow.jobs.plugin;
  assert.equal(plugin.strategy.matrix.repo, workflow.jobs.check.strategy.matrix.repo);
  assert.equal(plugin.strategy["fail-fast"], false);
  const names = plugin.steps.map((step) => step.name);
  assert.deepEqual(names.slice(-4), [
    "Lint with the consumer's released plugin",
    "Swap in the plugin from this commit",
    "Lint with the plugin from this commit",
    "Fail on new plugin diagnostics",
  ]);
  for (const step of plugin.steps.slice(names.indexOf("Install consumer dependencies"))) {
    assert.match(step.if, /steps\.detect\.outputs\.linter != 'none'/, `${step.name} must skip without a config`);
  }
  assert.match(plugin.steps.at(-1).run, /consumer-plugin-check\.cjs|CHECK_SCRIPT/);
  assert.match(plugin.env.CHECK_SCRIPT, /\.github\/scripts\/consumer-plugin-check\.cjs$/);
});

test("the plugin check installs frozen dependencies and swaps only the plugin tarball", () => {
  const steps = Object.fromEntries(workflow.jobs.plugin.steps.map((step) => [step.name, step.run ?? ""]));
  assert.match(steps["Install consumer dependencies"], /--frozen-lockfile/);
  assert.match(steps["Install consumer dependencies"], /npm ci/);
  assert.match(steps["Pack the plugin from this commit"], /pnpm --dir packages\/eslint-plugin-no-mistakes pack/);
  assert.match(steps["Swap in the plugin from this commit"], /\.tgz/);
  assert.doesNotMatch(steps["Swap in the plugin from this commit"], /install --frozen|update|upgrade/);
});

test("the summary requires every job", () => {
  const summary = workflow.jobs.summary;
  assert.deepEqual(summary.needs, Object.keys(workflow.jobs).filter((name) => name !== "summary"));
  const run = summary.steps[0].run;
  for (const name of summary.needs) {
    assert.match(summary.steps[0].env[`${name.toUpperCase()}_RESULT`], new RegExp(`needs\\.${name}\\.result`));
    assert.match(run, new RegExp(`"\\$${name.toUpperCase()}_RESULT" != success`));
  }
});

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { writeFileSync, cpSync, symlinkSync, existsSync, mkdirSync, readFileSync, mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";
import { detect, normalize, compare, render } from "./consumer-plugin-check.mts";

const fixtures = path.join(import.meta.dirname, "fixtures/consumer-plugin-check");
const script = path.join(import.meta.dirname, "consumer-plugin-check.mts");
const json = (name) => JSON.parse(readFileSync(path.join(fixtures, name), "utf8"));

test("detect finds the linter and config that load the plugin", () => {
  assert.deepEqual(detect(path.join(fixtures, "oxlint-app")), {
    linter: "oxlint", config: ".oxlintrc.json", packageManager: "pnpm", notice: "",
  });
  assert.deepEqual(detect(path.join(fixtures, "eslint-app")), {
    linter: "eslint", config: "eslint.config.mjs", packageManager: "npm", notice: "",
  });
  assert.equal(detect(path.join(fixtures, "both-app")).linter, "oxlint");
});

test("detect skips a consumer with no plugin config or no lockfile", () => {
  const noPlugin = detect(path.join(fixtures, "no-plugin-app"));
  assert.equal(noPlugin.linter, "none");
  assert.match(noPlugin.notice, /loads eslint-plugin-no-mistakes/);
  const noLock = detect(path.join(fixtures, "no-lock-app"));
  assert.equal(noLock.linter, "none");
  assert.match(noLock.notice, /lockfile/);
});

test("detect leaves symlinked lint configurations outside the scan", () => {
  assert.equal(detect(path.join(fixtures, "symlink-app")).linter, "none");
});

test("normalize rejects oxlint JSON without diagnostics", () => {
  assert.throws(() => normalize("oxlint", {}, ""), /missing its diagnostics array/);
});

test("normalize keeps only no-mistakes diagnostics from oxlint output", () => {
  assert.deepEqual(normalize("oxlint", json("oxlint-raw.json"), ""), [
    { rule: "example-rule", file: "src/a.ts", line: 4, message: "Example rule message." },
    { rule: "other-rule", file: "src/b.ts", line: 9, message: "Other rule." },
  ]);
});

test("normalize rejects an oxlint crash before discarding non-plugin diagnostics", () => {
  assert.throws(() => normalize("oxlint", json("oxlint-crash.json"), "/work/consumer"),
    /Oxlint could not lint example\.js: Error running JS plugin/);
});

test("normalize rejects Oxlint parse and source-read failures", () => {
  assert.throws(() => normalize("oxlint", json("oxlint-parse-error.json"), "/work/consumer"),
    /could not lint malformed\.js: Unexpected token/);
  assert.throws(() => normalize("oxlint", json("oxlint-read-error.json"), "/work/consumer"),
    /could not lint consumer source: Failed to open file/);
});

test("normalize ignores an uncoded oxlint unused-disable diagnostic", () => {
  assert.deepEqual(normalize("oxlint", json("oxlint-unused-disable.json"), ""), []);
});

test("normalize keeps only no-mistakes diagnostics from ESLint output and relativizes paths", () => {
  assert.deepEqual(normalize("eslint", json("eslint-raw.json"), "/work/consumer"), json("eslint-expected.json"));
});

test("normalize rejects a malformed ESLint report", () => {
  assert.throws(() => normalize("eslint", "not an ESLint report", ""), /array of file results/);
  assert.throws(() => normalize("eslint", json("eslint-incomplete.json"), ""), /messages array/);
});

test("Oxlint discovery retains plugin diagnostics enabled only in a nested configuration", () => {
  const root = path.join(fixtures, "nested-oxlint-app");
  const executable = path.resolve(import.meta.dirname, "../../node_modules/.bin/oxlint");
  const lint = (...args) => {
    const { status, stdout, stderr } = spawnSync(executable, [...args, "--format", "json", "nested/example.js"], {
      cwd: root,
      encoding: "utf8",
    });
    assert.ok(status === 0 || status === 1, stderr);
    return normalize("oxlint", JSON.parse(stdout), root);
  };
  const baseline = lint("-c", ".oxlintrc.json");
  const candidate = lint();
  assert.deepEqual(compare(baseline, candidate).added, [
    { rule: "nested-rule", file: "nested/example.js", line: 1, message: "Nested plugin rule." },
  ]);
});

test("compare reports candidate-only diagnostics as added and baseline-only as fixed", () => {
  const { added, fixed } = compare(json("baseline.json"), json("candidate.json"));
  assert.deepEqual(added.map((item) => `${item.rule} ${item.file}:${item.line}`), [
    "new-rule src/d.ts:7",
    "other-rule src/b.ts:9",
  ]);
  assert.deepEqual(fixed.map((item) => `${item.rule} ${item.file}:${item.line}`), ["example-rule src/c.ts:2"]);
});

test("compare passes when the candidate only matches or fixes the baseline", () => {
  const baseline = json("baseline.json");
  assert.deepEqual(compare(baseline, baseline), { added: [], fixed: [] });
  assert.equal(compare(baseline, []).added.length, 0);
});

test("render prints each new diagnostic and fixed ones as information", () => {
  const text = render(compare(json("baseline.json"), json("candidate.json")));
  assert.match(text, /^new: new-rule {2}src\/d\.ts:7 {2}New rule message\.$/m);
  assert.match(text, /^fixed: example-rule {2}src\/c\.ts:2 {2}Fixed later\.$/m);
  assert.match(text, /2 new, 1 fixed/);
});

test("render escapes filenames and multiline diagnostic text in annotations", () => {
  const item = { rule: "example-rule", file: "src/a,b:c.ts", line: 4, message: "50% complete\r\nFinish the change." };
  const [annotation, summary, total] = render({ added: [item], fixed: [] }).split("\n");
  assert.equal(annotation, "::error file=src/a%2Cb%3Ac.ts,line=4::new no-mistakes/example-rule diagnostic: 50%25 complete%0D%0AFinish the change.");
  assert.match(summary, /complete\\r\\nFinish/);
  assert.equal(total, "1 new, 0 fixed");
});

test("compare exits 1 on new diagnostics, 0 otherwise, and 2 on malformed input", () => {
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
  const f = (name) => path.join(fixtures, name);
  assert.equal(run("compare", f("baseline.json"), f("candidate.json")).status, 1);
  assert.equal(run("compare", f("baseline.json"), f("baseline.json")).status, 0);
  assert.equal(run("compare", f("malformed.json"), f("baseline.json")).status, 2);
});

test("normalize rejects ESLint fatal parse errors instead of dropping them", () => {
  const raw = [{ filePath: "/work/consumer/a.ts", messages: [{ ruleId: null, fatal: true, message: "Parsing error", line: 1 }] }];
  assert.throws(() => normalize("eslint", raw, "/work/consumer"), /could not lint/);
});

test("normalize command writes the filtered file", () => {
  const out = path.join(mkdtempSync(path.join(os.tmpdir(), "cpc-")), "out.json");
  const result = spawnSync(process.execPath, [script, "normalize", "oxlint", path.join(fixtures, "oxlint-raw.json"), out], { encoding: "utf8" });
  assert.equal(result.status, 0);
  assert.equal(JSON.parse(readFileSync(out, "utf8")).length, 2);
});

const workflow = readWorkflow(path.join(import.meta.dirname, "../workflows/consumer-check.yml"));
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
  assert.equal(plugin["cache-mode"], "none");
  assert.equal(plugin.strategy.matrix.repo, workflow.jobs.check.strategy.matrix.repo);
  assert.equal(plugin.strategy["fail-fast"], false);
  const names = plugin.steps.map((step) => step.name);
  assert.deepEqual(names.slice(-4), [
    "Lint with the consumer's released plugin",
    "Swap in the plugin from this commit",
    "Lint with the plugin from this commit",
    "Fail on new plugin diagnostics",
  ]);
  assert.ok(names.indexOf("Find the lint config that loads the plugin") < names.indexOf("Pack the plugin from this commit"));
  for (const step of plugin.steps.slice(names.indexOf("Pack the plugin from this commit"))) {
    assert.match(step.if, /steps\.detect\.outputs\.linter != 'none'/, `${step.name} must skip without a config`);
    assert.match(step.if, /steps\.yarn\.outputs\.major != '2'/, `${step.name} must skip unsupported Yarn`);
  }
  assert.match(plugin.steps.at(-1).run, /consumer-plugin-check\.mts|CHECK_SCRIPT/);
  assert.match(plugin.env.CHECK_SCRIPT, /\.github\/scripts\/consumer-plugin-check\.mts$/);
});

test("the plugin job skips Yarn 2 before packing and reports the resolved major", (context) => {
  const steps = workflow.jobs.plugin.steps;
  const version = steps.find((step) => step.id === "yarn");
  assert.ok(steps.indexOf(version) < steps.findIndex((step) => step.name === "Pack the plugin from this commit"));
  const scratch = mkdtempSync(path.join(os.tmpdir(), "consumer-yarn-"));
  context.after(() => rmSync(scratch, { recursive: true, force: true }));
  const run = (value) => {
    const output = path.join(scratch, value);
    const { status, stdout, stderr } = spawnSync("bash", ["-c", `corepack() { printf '%s\\n' "$YARN_TEST_VERSION"; }\n${version.run}`], {
      env: { ...process.env, GITHUB_OUTPUT: output, YARN_TEST_VERSION: value },
      encoding: "utf8",
    });
    assert.equal(status, 0, stderr);
    return { stdout, output: readFileSync(output, "utf8") };
  };
  const yarnTwo = run("2.4.3");
  assert.equal(yarnTwo.output, "major=2\n");
  assert.match(yarnTwo.stdout, /Skipping the plugin check: Yarn 2/);
  for (const major of ["1", "3", "4"]) {
    const supported = run(`${major}.0.0`);
    assert.equal(supported.output, `major=${major}\n`);
    assert.equal(supported.stdout, "");
  }
});

test("the plugin check installs frozen dependencies and swaps only the plugin tarball", () => {
  const steps = Object.fromEntries(workflow.jobs.plugin.steps.map((step) => [step.name, step.run ?? ""]));
  assert.match(steps["Install consumer dependencies"], /--frozen-lockfile/);
  assert.match(steps["Install consumer dependencies"], /npm ci/);
  assert.match(steps["Pack the plugin from this commit"], /pnpm --dir packages\/eslint-plugin-no-mistakes pack/);
  assert.match(steps["Swap in the plugin from this commit"], /\.tgz/);
  assert.doesNotMatch(steps["Swap in the plugin from this commit"], /install --frozen|update|upgrade/);
});

test("both lint runs select the Yarn binary and keep Classic output quiet", () => {
  const steps = workflow.jobs.plugin.steps.filter((step) => step.name.startsWith("Lint with"));
  assert.equal(steps.length, 2);
  for (const step of steps) {
    assert.equal(step.env.YARN_MAJOR, "${{ steps.yarn.outputs.major }}");
    assert.match(step.run, /corepack yarn --silent exec --/);
    assert.match(step.run, /corepack yarn bin "\$LINTER"/);
    assert.match(step.run, /runner=\(corepack yarn node\)/);
    assert.match(step.run, /lint=\(oxlint\)/);
    assert.match(step.run, /lint=\(eslint --config "\$CONFIG"\)/);
  }
});

test("both candidate jobs use the source SHA resolved once in setup", () => {
  const { setup, build, plugin } = workflow.jobs;
  const resolve = setup.steps.find((step) => step.name === "Resolve the requested source ref");
  assert.equal(resolve.if, "${{ inputs.source_ref != '' }}");
  assert.equal(resolve.with.ref, "${{ inputs.source_ref }}");
  assert.equal(setup.outputs.sha, "${{ steps.source.outputs.sha }}");
  const pin = setup.steps.find((step) => step.id === "source");
  assert.equal(pin.env.EVENT_SHA, "${{ github.sha }}");
  assert.match(pin.run, /git rev-parse HEAD/);
  for (const job of [build, plugin]) {
    assert.equal(job.needs, "setup");
    assert.equal(job.steps[0].with.ref, "${{ needs.setup.outputs.sha }}");
  }
});

test("the summary requires every blocking job", () => {
  const summary = workflow.jobs.summary;
  assert.deepEqual(summary.needs, Object.keys(workflow.jobs).filter((name) => name !== "summary" && name !== "outside"));
  const run = summary.steps[0].run;
  for (const name of summary.needs) {
    assert.match(summary.steps[0].env[`${name.toUpperCase()}_RESULT`], new RegExp(`needs\\.${name}\\.result`));
    assert.match(run, new RegExp(`"\\$${name.toUpperCase()}_RESULT" != success`));
  }
});

test("CLI exits 2 with usage on unknown subcommand", () => {
  const result = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "consumer-plugin-check.mts"), "unknown"],
    { encoding: "utf8" },
  );
  assert.equal(result.status, 2);
  assert.match(result.stderr, /usage: consumer-plugin-check\.mts/);
});

test("the consumer job allows all Vouchington steps to reach their own deadlines", () => {
  const job = workflow.jobs.check;
  const minutes = job.steps.reduce((sum, step) => sum + step["timeout-minutes"], 0);
  assert.ok(job["timeout-minutes"] >= minutes, `consumer steps need ${minutes} minutes`);
});

test("only Vouchington migrates PostgreSQL and generates the catalog before check", () => {
  const { services, steps } = workflow.jobs.check;
  assert.equal(workflow.jobs.check["cache-mode"], "none");
  const condition = "${{ matrix.repo == 'vouchington/vouchington' }}";
  assert.match(
    services.postgres.image,
    /^\$\{\{ matrix\.repo == 'vouchington\/vouchington' && 'ghcr\.io\/vouchington\/dependency-pgvector:pg18@sha256:[a-f0-9]{64}' \|\| '' \}\}$/,
  );
  const check = steps.findIndex((step) => step.name === "Run no-mistakes check");
  const setup = steps.slice(check - 4, check);
  for (const step of setup) {
    assert.equal(step.if, condition);
    assert.equal(step["continue-on-error"], undefined);
  }
  const [, install, migrate, generate] = setup;
  assert.match(install.run, /pnpm install --frozen-lockfile/);
  assert.equal(migrate.run, "node data-stores/psql/migrate.mts");
  assert.equal(migrate["working-directory"], "consumer/backend");
  assert.equal(migrate.env.ENVIRONMENT, "staging");
  assert.equal(generate.run, "pnpm run db:no-mistakes-catalog");
  assert.equal(generate["working-directory"], "consumer");
  assert.match(generate.env.DATABASE_URL, /job.services.postgres.ports\['5432'\]/);
  assert.equal(generate.env.DATABASE_URL, migrate.env.DATABASE_URL);
  assert.equal(steps[check].if, undefined);
});

test("the consumer leg passes only clean checks and proven baseline shrinkage", (t) => {
  const step = workflow.jobs.check.steps.find(({ name }) => name === "Run no-mistakes check");
  const { report, cases } = JSON.parse(readFileSync(path.join(import.meta.dirname, "fixtures/consumer-check/cases.json"), "utf8"));
  const cwd = mkdtempSync(path.join(os.tmpdir(), "consumer-check-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(path.join(cwd, "consumer"));
  const results = {};
  for (const [name, input] of Object.entries(cases)) {
    const summary = path.join(cwd, name);
    const data = structuredClone(report);
    if (input.message) data.rules[0].message = input.message;
    if (input.finding) data.rules = [input.finding];
    if (input.extra) data.rules.push(input.extra);
    const result = spawnSync("bash", ["-c", step.run], {
      cwd,
      encoding: "utf8",
      env: {
        ...process.env,
        RUNNER_TEMP: path.join(import.meta.dirname, "fixtures/consumer-check"),
        GITHUB_STEP_SUMMARY: summary,
        CHECK_STATUS: String(input.status ?? 1),
        REPORT: input.raw ?? JSON.stringify({ ...data, ...input.fields }),
      },
    });
    results[name] = { status: result.status, summary: existsSync(summary) ? readFileSync(summary, "utf8") : "" };
  }
  assert.deepEqual(results, JSON.parse(readFileSync(path.join(import.meta.dirname, "fixtures/consumer-check/expected.json"), "utf8")));
});

test("catalog growth requires pinned abstentions for every new statement", (t) => {
  const step = workflow.jobs.check.steps.find(({ name }) => name === "Run no-mistakes check");
  const root = path.join(import.meta.dirname, "fixtures/consumer-check");
  const cwd = mkdtempSync(path.join(os.tmpdir(), "consumer-catalog-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const consumer = path.join(cwd, "consumer");
  cpSync(path.join(root, "catalog"), consumer, { recursive: true });
  symlinkSync(path.resolve(import.meta.dirname, "../.."), path.join(cwd, "tools"));
  mkdirSync(path.join(consumer, "node_modules/.bin"), { recursive: true });
  symlinkSync(path.join(root, "cli/pinned"), path.join(consumer, "node_modules/.bin/no-mistakes"));
  symlinkSync(path.join(root, "seed"), path.join(consumer, "node_modules/no-mistakes"));
  for (const name of ["main", "earlier", "mixed", "shared", "missing", "opaque", "parse"]) {
    const summary = path.join(cwd, name);
    const result = spawnSync("bash", ["-c", step.run], {
      cwd,
      encoding: "utf8",
      env: {
        ...process.env,
        RUNNER_TEMP: root,
        GITHUB_STEP_SUMMARY: summary,
        SQL_BASELINE: "baseline.json",
        CHECK_STATUS: "1",
        PINNED: name === "missing" ? "main.json" : name === "parse" ? "parse.json" : "pinned.json",
        REPORT: readFileSync(path.join(consumer, ["missing", "parse"].includes(name) ? "main.json" : name + ".json"), "utf8"),
      },
    });
    const accepted = ["main", "earlier", "mixed"].includes(name);
    assert.equal(result.status, accepted ? 0 : 1, name + result.stderr);
    if (name === "main") {
      assert.ok(result.stdout.includes([
        "Pinned packages: seed@1.2.3 sprout@1.2.4",
        "Pinned binary SHA256: ba2603135b189e1ec22b7ab143e7b24c53f729b8ca4e26c5ce1daec76fa01468",
        "Pinned command: node_modules/.bin/no-mistakes --timeout 0 --lock-timeout 0 check --root . --format json --include-sql-verdicts > ../reports/pinned.json",
      ].join("\n")), result.stdout);
    }
    if (accepted) assert.match(readFileSync(summary, "utf8"), /newly resolved by main/);
    else assert.equal(existsSync(summary), false);
  }
});

test("consumer diagnostics bound each section and retain the full report on failure", (t) => {
  const steps = workflow.jobs.check.steps;
  const check = steps.find((step) => step.name === "Run no-mistakes check");
  const upload = steps.find((step) => step.name === "Upload consumer check reports");
  assert.notEqual(check["continue-on-error"], true);
  assert.match(upload.if, /always\(\)/);
  assert.equal(upload["continue-on-error"], true);
  assert.equal(upload.with.path, "reports/*.json");
  assert.equal(upload.with["if-no-files-found"], "warn");
  const root = path.join(import.meta.dirname, "fixtures/consumer-check");
  const cwd = mkdtempSync(path.join(os.tmpdir(), "consumer-report-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(path.join(cwd, "consumer"));
  const report = readFileSync(path.join(root, "diagnostics.json"), "utf8");
  const result = spawnSync("bash", ["-c", check.run], {
    cwd,
    encoding: "utf8",
    env: { ...process.env, RUNNER_TEMP: root, REPORT: report.trimEnd(), CHECK_STATUS: "1" },
  });
  assert.equal(result.status, 1, result.stderr);
  assert.equal(readFileSync(path.join(cwd, "reports/check.json"), "utf8"), report);
  assert.doesNotMatch(result.stdout, /Pinned /);
  assert.match(result.stdout, /alpha.ts.*…/);
  assert.match(result.stdout, /sample-10.*\n  2 more/);
  assert.doesNotMatch(result.stdout, /sample-11|excluded/);
  for (const key of [
    "warnings",
    "incomplete",
    "codebase",
    "react",
    "queues",
    "integration",
    "baselineRatchet.new",
    "baselineRatchet.growth",
  ]) {
    assert.ok(result.stdout.includes(key + " (1)"), result.stdout);
  }
});

test("catalog recovery follows only the executed builder with matching resolution evidence", (t) => {
  const cwd = mkdtempSync(path.join(os.tmpdir(), "catalog-origin-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  cpSync(path.join(import.meta.dirname, "fixtures/consumer-check/catalog"), cwd, { recursive: true });
  symlinkSync(path.resolve(import.meta.dirname, "../../node_modules"), path.join(cwd, "node_modules"));
  const script = path.join(import.meta.dirname, "consumer-catalog.mts");
  const report = JSON.parse(readFileSync(path.join(cwd, "garden.json"), "utf8"));
  function check(candidate, error?: RegExp) {
    writeFileSync(path.join(cwd, "candidate.json"), JSON.stringify(candidate));
    const result = spawnSync(process.execPath, [script, "candidate.json", "garden-pinned.json", "baseline.json"], {
      cwd, encoding: "utf8",
    });
    assert.equal(result.status, error ? 1 : 0, result.stderr);
    if (error) assert.match(result.stderr, error);
  }
  check(report);
  const [first, second] = report.sqlVerdicts;
  check({ ...report, sqlVerdicts: [second] }, /Missing resolution evidence/);
  check({ ...report, sqlVerdicts: [first, { ...second, profile: { executorNames: ["other"] } }] }, /Missing resolution evidence/);
  const pinned = JSON.parse(readFileSync(path.join(cwd, "garden-pinned.json"), "utf8"));
  check({ ...report, sqlVerdicts: [first, second, pinned.sqlVerdicts[0]] }, /Missing resolution evidence/);
  const unrelated = structuredClone(report);
  unrelated.rules[0].message = unrelated.rules[0].message.replace(":15#", ":20#");
  check(unrelated, /Cannot prove newly resolved SQL/);
});

test("catalog growth needs evidence beyond identical exhaustive unions at a call", (t) => {
  const cwd = mkdtempSync(path.join(os.tmpdir(), "catalog-union-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  cpSync(path.join(import.meta.dirname, "fixtures/consumer-check/catalog"), cwd, { recursive: true });
  symlinkSync(path.resolve(import.meta.dirname, "../../node_modules"), path.join(cwd, "node_modules"));
  const verifier = path.join(import.meta.dirname, "consumer-catalog.mts");
  const main = JSON.parse(readFileSync(path.join(cwd, "garden.json"), "utf8"));
  const pinned = JSON.parse(readFileSync(path.join(cwd, "garden-pinned.json"), "utf8"));
  const [first] = main.sqlVerdicts;

  function verify() {
    writeFileSync(path.join(cwd, "release.json"), JSON.stringify(pinned));
    return spawnSync(process.execPath, [verifier, "garden.json", "release.json", "baseline.json"], {
      cwd, encoding: "utf8",
    });
  }

  // Both added objects are attributable when both executors previously abstained.
  const control = verify();
  assert.equal(control.status, 0, control.stderr);

  // A union verdict summarizes an obligation. It gives neither the number
  // nor the identity of the alternatives, even at the same byte span.
  pinned.sqlVerdicts[0] = first;
  function expectUnexplainedGrowth() {
    const result = verify();
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stderr, /Cannot prove newly resolved SQL at garden\.mts:4/);
  }
  expectUnexplainedGrowth();

  // Evidence for the other call in the same file cannot cover the first.
  pinned.sqlVerdicts.shift();
  expectUnexplainedGrowth();
});

test("catalog growth accepts an arm the release left out of a conditional it had resolved", (t) => {
  const cwd = mkdtempSync(path.join(os.tmpdir(), "catalog-arm-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  cpSync(path.join(import.meta.dirname, "fixtures/consumer-check/catalog"), cwd, { recursive: true });
  symlinkSync(path.resolve(import.meta.dirname, "../../node_modules"), path.join(cwd, "node_modules"));
  const verifier = path.join(import.meta.dirname, "consumer-catalog.mts");
  const report = JSON.parse(readFileSync(path.join(cwd, "trellis.json"), "utf8"));
  function verify({ line = 7, target = "buds", main = report.sqlVerdicts, pinned = report.sqlVerdicts } = {}) {
    const [rule] = report.rules;
    const message = rule.message.replace("buds:", `${target}:`).replace(":7#", `:${line}#`);
    writeFileSync(path.join(cwd, "main.json"), JSON.stringify({ rules: [{ ...rule, target, message }], sqlVerdicts: main }));
    writeFileSync(path.join(cwd, "release.json"), JSON.stringify({ rules: [], sqlVerdicts: pinned }));
    writeFileSync(path.join(cwd, "counts.json"), JSON.stringify({ [target]: ["sprout.mts:9#1"] }));
    return spawnSync(process.execPath, [verifier, "main.json", "release.json", "counts.json"], { cwd, encoding: "utf8" });
  }
  const accepted = verify();
  assert.equal(accepted.status, 0, accepted.stderr);

  const [pick, mixed, chained, wrapped] = report.sqlVerdicts;
  const unproven = { ...pick, evidence: undefined, status: "abstain" };
  const abstained = (verdict) => ({
    ...verdict, rule: "postgres-catalog-counts", subcheck: "sql-counts", status: "abstain", advisory: true,
    residualReasons: ["executed SQL is not statically recoverable"],
  });

  // A chain of `append` calls still executes the statement it starts with.
  const recovered = verify({ line: 21, pinned: [abstained(chained)] });
  assert.equal(recovered.status, 0, recovered.stderr);
  for (const [name, options] of Object.entries({
    "the other arm lacks the shape": { line: 5 },
    "no arm has the shape": { target: "roots" },
    "an arm is not a static template": { line: 15 },
    "a chained call can return something else": { line: 27, pinned: [abstained(wrapped)] },
    "the release never resolved the call": { pinned: [mixed] },
    "the release abstained at the call": { pinned: [unproven, mixed] },
    "main does not resolve the call": { main: [mixed] },
  })) {
    const refused = verify(options);
    assert.equal(refused.status, 1, name);
    assert.match(refused.stderr, /Cannot prove newly resolved SQL at trellis\.mts/, name);
  }
  report.rules[0].affectedRules = ["postgres-catalog-counts", "postgres-no-offset"];
  const grouped = verify();
  assert.equal(grouped.status, 1);
  assert.match(grouped.stderr, /unreadable query/);
});

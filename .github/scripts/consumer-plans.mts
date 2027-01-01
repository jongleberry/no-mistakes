import { spawnSync } from "node:child_process";
import { appendFileSync, mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { download, release } from "./outside-check.mts";
import cases from "./consumer-plans.json" with { type: "json" };

type Case = (typeof cases)[number];

function plan(cli: string, cwd: string, { runner, file }: Case) {
  const result = spawnSync(
    resolve(cli),
    [
      "tests",
      "plan",
      runner,
      "--root",
      ".",
      "--changed-file",
      file,
      "--full-suite-threshold",
      "off",
      "--format",
      "json",
      "--timeout",
      "120",
      "--lock-timeout",
      "0",
    ],
    { cwd, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  if (result.error) throw result.error;
  if (result.status !== 0)
    throw new Error(
      `CLI failed (${result.status ?? result.signal}): ${result.stderr.trim().slice(-500)}`,
    );
  const report = JSON.parse(result.stdout);
  if (typeof report.fallback_triggered !== "boolean" || !Array.isArray(report.selected_tests)) {
    throw new Error("Invalid plan");
  }
  const tests = report.selected_tests.map((test) => {
    if (typeof test?.test_file !== "string" || !test.test_file)
      throw new Error("Invalid test file");
    return test.test_file;
  });
  return {
    tests: new Set<string>(tests),
    fallback: report.fallback_triggered,
    reason: report.fallback_reason,
  };
}

function compare(row: Case, baseline: ReturnType<typeof plan>, candidate: ReturnType<typeof plan>) {
  const failures = [];
  if (candidate.fallback && !row.fullSuite) {
    failures.push(
      `unexpected full suite (${candidate.reason || "no reason reported"}). Fix the planner or review the fullSuite expectation.`,
    );
  }
  for (const reason of Object.values(row.acceptedLosses)) {
    if (typeof reason !== "string" || !reason.trim())
      throw new Error("Give each accepted loss a reason");
  }
  const lost = [...baseline.tests].filter(
    (test) => !candidate.tests.has(test) && !Object.hasOwn(row.acceptedLosses, test),
  );
  if (lost.length) {
    failures.push(
      `lost ${lost.length}: ${lost.slice(0, 5).join(", ")}. Restore selection or record each intentional loss with a reason in consumer-plans.json under acceptedLosses.`,
    );
  }
  return failures;
}

function check(root: string, candidate: string, baseline: string, rows = cases) {
  let failed = false;
  const lines = rows.map((row) => {
    const cwd = join(root, row.repo);
    const prefix = `${row.repo} ${row.runner} ${row.file}`;
    try {
      if (!statSync(join(cwd, row.file), { throwIfNoEntry: false })?.isFile()) {
        throw new Error("Missing changed file. Replace the case in consumer-plans.json.");
      }
      const before = plan(baseline, cwd, row);
      const after = baseline === candidate ? before : plan(candidate, cwd, row);
      const failures = compare(row, before, after);
      if (failures.length) failed = true;
      return `${prefix} ${before.tests.size} -> ${after.tests.size} ${failures.join(" ") || "OK"}`;
    } catch (error) {
      failed = true;
      return `${prefix} ERROR ${error.message}`;
    }
  });
  return { failed, lines };
}

export function main([candidate, root, baseline]: string[], rows = cases) {
  // Neither curl for the redirected asset nor either CLI should inherit the token.
  const token = process.env.PLAN_RELEASE_TOKEN;
  delete process.env.PLAN_RELEASE_TOKEN;
  const dir = mkdtempSync(join(tmpdir(), "consumer-plans-"));
  try {
    const published =
      baseline ??
      release(
        dir,
        (url, path) => download(url, path, 40000, { retry: true }),
        dir,
        (url, path) => download(url, path, 40000, { retry: true, token }),
      );
    const { failed, lines } = check(root, candidate, published, rows);
    const report = lines.map((line) => "    " + line.replaceAll(/[\r\n]/g, " ")).join("\n");
    console.log(report);
    if (process.env.GITHUB_STEP_SUMMARY) {
      appendFileSync(
        process.env.GITHUB_STEP_SUMMARY,
        "## Consumer test plans (release -> candidate)\n\n" + report + "\n",
      );
    }
    return failed ? 1 : 0;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (import.meta.main) process.exitCode = main(process.argv.slice(2));

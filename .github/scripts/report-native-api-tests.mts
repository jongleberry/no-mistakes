import fs from "node:fs";
import path from "node:path";
import {
  readLockEvents,
  analyzeLockEvents,
  attributeSlowTests,
  formatHolder,
  defaultLockEventsPath,
} from "./native-api-lock-events.mts";

const LIMIT_MS = 5_000;
const TOP_COUNT = 10;

function summarize(report, { lockEvents = [] } = {}) {
  if (!report || !Array.isArray(report.testResults) || report.testResults.length === 0) {
    throw new Error("Vitest JSON report has no testResults");
  }

  const rows = [];
  for (const file of report.testResults) {
    if (typeof file.name !== "string" || !Array.isArray(file.assertionResults)) {
      throw new Error("Vitest JSON report has an invalid test result");
    }
    for (const test of file.assertionResults) {
      if (
        typeof test.fullName !== "string" ||
        !["passed", "failed", "pending", "skipped", "todo"].includes(test.status)
      ) {
        throw new Error(`Vitest JSON report has an invalid assertion in ${file.name}`);
      }
      const completed = test.status === "passed" || test.status === "failed";
      if (
        completed &&
        (typeof test.duration !== "number" || !Number.isFinite(test.duration) || test.duration < 0)
      ) {
        throw new Error(`Completed test has no finite duration: ${file.name} > ${test.fullName}`);
      }
      if (
        test.duration != null &&
        (typeof test.duration !== "number" || !Number.isFinite(test.duration) || test.duration < 0)
      ) {
        throw new Error(`Test has an invalid duration: ${file.name} > ${test.fullName}`);
      }
      rows.push({
        file: file.name,
        name: test.fullName,
        status: test.status,
        durationMs: test.duration ?? null,
      });
    }
  }
  if (
    rows.length === 0 ||
    !rows.some((row) => row.status === "passed" || row.status === "failed")
  ) {
    throw new Error("Vitest JSON report has no completed tests");
  }
  if (Number.isInteger(report.numTotalTests) && report.numTotalTests !== rows.length) {
    throw new Error(
      `Vitest JSON test count mismatch: ${report.numTotalTests} reported, ${rows.length} listed`,
    );
  }
  const completed = rows.filter((row) => row.status === "passed" || row.status === "failed");
  const slowPassed = rows.filter((row) => row.status === "passed" && row.durationMs >= LIMIT_MS);
  const ranked = [...completed].sort(
    (a, b) =>
      b.durationMs - a.durationMs || a.file.localeCompare(b.file) || a.name.localeCompare(b.name),
  );
  const lockAttributions = attributeSlowTests(slowPassed, analyzeLockEvents(lockEvents));
  const measuredCalls = lockEvents.filter(
    (call) => typeof call?.request === "string" && Number.isFinite(call.cpuMs) && call.cpuMs >= 0,
  );
  const overBudgetCalls = measuredCalls.filter((call) => call.cpuMs >= LIMIT_MS);
  return { rows, completed, slowPassed, ranked, lockAttributions, measuredCalls, overBudgetCalls };
}

function csvCell(value) {
  const string = value == null ? "" : String(value);
  return `"${string.replaceAll('"', '""')}"`;
}

function csv(rows) {
  return (
    [
      "file,test,status,duration_ms",
      ...rows.map((row) => [row.file, row.name, row.status, row.durationMs].map(csvCell).join(",")),
    ].join("\n") + "\n"
  );
}

function markdown(summary, { reportOnly = false, nativeCpu = false } = {}) {
  const counts = {};
  for (const row of summary.rows) counts[row.status] = (counts[row.status] ?? 0) + 1;
  const lines = [
    "### Real N-API test timing",
    "",
    `Completed: ${summary.completed.length}; passed: ${counts.passed ?? 0}; failed: ${counts.failed ?? 0}; skipped: ${counts.skipped ?? 0}; pending: ${counts.pending ?? 0}; todo: ${counts.todo ?? 0}.`,
    `Passed tests at or above ${LIMIT_MS} ms: ${summary.slowPassed.length}.`,
    nativeCpu
      ? `Timing gate: ${LIMIT_MS} ms process CPU per isolated native call (${reportOnly ? "report-only" : "enforced"}). Test wall times are informational.`
      : `Timing gate: ${reportOnly ? "report-only (threshold breaches warn)" : "enforced"}.`,
    "",
    "| Duration (ms) | Status | Test | File |",
    "| ---: | --- | --- | --- |",
  ];
  for (const row of summary.ranked.slice(0, TOP_COUNT)) {
    const safe = (value) => String(value).replaceAll("|", "\\|").replaceAll("\n", " ");
    lines.push(
      `| ${row.durationMs.toFixed(1)} | ${row.status} | ${safe(row.name)} | ${safe(row.file)} |`,
    );
  }
  if (nativeCpu) {
    lines.push(
      "",
      `Native calls measured: ${summary.measuredCalls.length}. At or above ${LIMIT_MS} ms CPU: ${summary.overBudgetCalls.length}.`,
    );
    for (const call of summary.overBudgetCalls) {
      lines.push(
        `- ${call.cpuMs.toFixed(1)} ms CPU: ${call.request} (${call.test ?? "no test name"}).`,
      );
    }
  }
  if (summary.lockAttributions?.length > 0) {
    lines.push(
      "",
      "#### Lock attribution for over-budget tests",
      "",
      "Hold and wait times are estimated from JS-side call spans on the same lock key.",
      "",
    );
    for (const item of summary.lockAttributions) {
      if (item.blockedBy.length > 0) {
        const holders = item.blockedBy.map(formatHolder).join("; ");
        lines.push(
          `- \`${item.name}\` (${item.durationMs.toFixed(1)} ms total, estimated wait ${item.totalWaitMs.toFixed(1)} ms): blocked by ${holders}.`,
        );
      } else if (item.ownRequests.length > 0) {
        const own = item.ownRequests
          .map((req) => `${req.request} (${req.heldMs.toFixed(1)} ms estimated call duration)`)
          .join("; ");
        lines.push(
          `- \`${item.name}\` (${item.durationMs.toFixed(1)} ms total): active native call(s) ${own}.`,
        );
      }
    }
  }
  return lines.join("\n") + "\n";
}

function parseArgs(args) {
  const usage =
    "usage: report-native-api-tests.mts <vitest-json> <output-dir> [--report-only] [--native-cpu] [--lock-events <jsonl>]";
  let input;
  let outputDir;
  let reportOnly = false;
  let nativeCpu = false;
  let lockEventsPath = null;
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--report-only") {
      if (reportOnly) throw new Error(usage);
      reportOnly = true;
    } else if (arg === "--native-cpu") {
      if (nativeCpu) throw new Error(usage);
      nativeCpu = true;
    } else if (arg === "--lock-events") {
      lockEventsPath = args[i + 1];
      if (!lockEventsPath) throw new Error(usage);
      i += 1;
    } else if (arg.startsWith("-")) {
      throw new Error(usage);
    } else if (!input) {
      input = arg;
    } else if (!outputDir) {
      outputDir = arg;
    } else {
      throw new Error(usage);
    }
  }
  if (!input || !outputDir) throw new Error(usage);
  return { input, outputDir, reportOnly, nativeCpu, lockEventsPath };
}

function slowFailureMessage(summary) {
  let message = `${summary.slowPassed.length} passed real N-API test(s) reached ${LIMIT_MS} ms`;
  const blocked = (summary.lockAttributions ?? []).filter((item) => item.blockedBy.length > 0);
  if (blocked.length > 0) {
    const details = blocked
      .map((item) => `${item.name} blocked by ${item.blockedBy.map(formatHolder).join(", ")}`)
      .join("; ");
    message += ` (${details})`;
  }
  return message;
}

function main(args = process.argv.slice(2)) {
  const { input, outputDir, reportOnly, nativeCpu, lockEventsPath } = parseArgs(args);
  const report = JSON.parse(fs.readFileSync(input, "utf8"));
  const resolvedLockPath = lockEventsPath ?? defaultLockEventsPath(input);
  const lockEvents = readLockEvents(resolvedLockPath);
  const summary = summarize(report, { lockEvents });
  const md = markdown(summary, { reportOnly, nativeCpu });
  fs.mkdirSync(outputDir, { recursive: true });
  fs.writeFileSync(path.join(outputDir, "native-api-tests-durations.csv"), csv(summary.rows));
  fs.writeFileSync(path.join(outputDir, "native-api-tests-summary.md"), md);
  process.stdout.write(md);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, md);
  if (nativeCpu && summary.measuredCalls.length === 0) {
    throw new Error(
      `Expected native calls but measured none. Check the native CPU trace at ${resolvedLockPath}.`,
    );
  }
  const overBudget = nativeCpu ? summary.overBudgetCalls.length : summary.slowPassed.length;
  if (overBudget > 0) {
    const message = nativeCpu
      ? `${overBudget} real N-API call(s) reached ${LIMIT_MS} ms CPU`
      : slowFailureMessage(summary);
    if (reportOnly) process.stdout.write(`::warning::${message} (report-only)\n`);
    else throw new Error(message);
  }
}

if (import.meta.main) {
  try {
    main();
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  }
}

export { summarize, csv, markdown, main };

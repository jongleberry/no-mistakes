import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import {
  discoverVitestFiles,
  globToRegExp,
  loadVitestConfig,
} from "../../scripts/vitest-inventory.mts";
import { buildSummary, renderMarkdown } from "../../scripts/test-plan-summary.mts";

const DEFAULT_CLI_BIN = "target/debug/no-mistakes";
const DEFAULT_OUT_DIR = "target/shadow-test-plan";
const DEFAULT_TIMEOUT_SECONDS = 90;
const MAX_BUFFER = 64 * 1024 * 1024;

const CLI_FLAGS = {
  "--base": ["baseSha", String],
  "--head": ["headSha", String],
  "--cli": ["cliBin", String],
  "--out-dir": ["outDir", String],
  "--root": ["root", String],
  "--timeout": ["timeoutSeconds", Number],
};

function parseTimings(stderr) {
  const timings = {};
  for (const line of String(stderr || "").split(/\r?\n/)) {
    const match = line.match(/^\[timing\]\s+([^:]+):\s+([0-9]+(?:\.[0-9]+)?)ms\s*$/);
    if (match) timings[match[1]] = Number(match[2]);
  }
  return timings;
}

function formatCommandError({ spawnError, status, signal, parseError }) {
  if (spawnError) return spawnError.message;
  if (status !== 0) {
    const sig = signal ? ` (signal ${signal})` : "";
    const jsonNote = parseError ? `; invalid JSON: ${parseError}` : "";
    return `Exited with code ${status}${sig}${jsonNote}`;
  }
  return parseError ? `Invalid JSON stdout: ${parseError}` : "Empty stdout from planner";
}

function parseJsonStdout(stdout) {
  if (!stdout.trim()) return { data: null, parseError: null };
  try {
    return { data: JSON.parse(stdout), parseError: null };
  } catch (err) {
    return { data: null, parseError: err.message };
  }
}

function runPlannerCommand({ cliBin, args, cwd, spawnSyncFn = spawnSync }) {
  const started = Date.now();
  const res = spawnSyncFn(cliBin, args, { cwd, encoding: "utf8", maxBuffer: MAX_BUFFER });
  const wallMs = Date.now() - started;
  if (res.error?.code === "ENOENT") throw new Error(`no-mistakes CLI binary not found: ${cliBin}`);
  const stdout = res.stdout || "";
  const stderr = res.stderr || "";
  const { data, parseError } = parseJsonStdout(stdout);
  const ok = !res.error && res.status === 0 && parseError === null && data !== null;
  const error = ok
    ? null
    : formatCommandError({
        spawnError: res.error,
        status: res.status,
        signal: res.signal,
        parseError,
      });
  return {
    ok,
    exitCode: res.status ?? null,
    signal: res.signal ?? null,
    error,
    data,
    rawStdout: stdout,
    stderr,
    timingsMs: parseTimings(stderr),
    wallMs,
  };
}

function artifactPayload(result) {
  if (result.data !== null) return `${JSON.stringify(result.data, null, 2)}\n`;
  return `${JSON.stringify({ ok: false, exitCode: result.exitCode, signal: result.signal, error: result.error, stderr: result.stderr, rawStdout: result.rawStdout }, null, 2)}\n`;
}

function resolveCliPath(root, cliBin) {
  return cliBin.includes("/") || cliBin.includes("\\") ? path.resolve(root, cliBin) : cliBin;
}

function runShadowPlan(options = {}) {
  const root = path.resolve(options.root || process.cwd());
  const baseSha = options.baseSha ?? process.env.BASE_SHA ?? "";
  const headSha = options.headSha ?? process.env.HEAD_SHA ?? "";
  if (!baseSha || !headSha) throw new Error("shadow-test-plan requires BASE_SHA and HEAD_SHA");
  const cliBin = options.cliBin ?? process.env.NO_MISTAKES_CLI_BIN ?? DEFAULT_CLI_BIN;
  const resolvedCli = resolveCliPath(root, cliBin);
  const outDir = path.resolve(
    root,
    options.outDir ?? process.env.SHADOW_TEST_PLAN_DIR ?? DEFAULT_OUT_DIR,
  );
  const timeoutSeconds = Number(
    options.timeoutSeconds ?? process.env.SHADOW_PLAN_TIMEOUT_SECONDS ?? DEFAULT_TIMEOUT_SECONDS,
  );
  const spawnSyncFn = options.spawnSyncFn || spawnSync;
  const baseArgs = [
    "--root",
    ".",
    "--base",
    baseSha,
    "--head",
    headSha,
    "--format",
    "json",
    "--timings",
    "--timeout",
    String(timeoutSeconds),
  ];
  const impacted = runPlannerCommand({
    cliBin: resolvedCli,
    args: ["impacted-checks", ...baseArgs],
    cwd: root,
    spawnSyncFn,
  });
  const vitest = runPlannerCommand({
    cliBin: resolvedCli,
    args: ["tests", "plan", "vitest", "--full-suite-threshold", "off", ...baseArgs],
    cwd: root,
    spawnSyncFn,
  });
  const vitestInventory = discoverVitestFiles(root);
  const summary = buildSummary({ baseSha, headSha, cliBin, impacted, vitest, vitestInventory });
  const markdown = renderMarkdown(summary, vitest.data);
  fs.mkdirSync(outDir, { recursive: true });
  fs.writeFileSync(path.join(outDir, "impacted-checks.json"), artifactPayload(impacted));
  fs.writeFileSync(path.join(outDir, "vitest-plan.json"), artifactPayload(vitest));
  fs.writeFileSync(
    path.join(outDir, "shadow-plan-summary.json"),
    `${JSON.stringify(summary, null, 2)}\n`,
  );
  fs.writeFileSync(path.join(outDir, "shadow-plan-summary.md"), markdown);
  const stepSummary = options.stepSummaryPath ?? process.env.GITHUB_STEP_SUMMARY;
  if (stepSummary) fs.appendFileSync(stepSummary, markdown);
  if (!impacted.ok || !vitest.ok) {
    console.warn(
      `shadow-test-plan recorded planner failure: impacted-checks ok=${impacted.ok}, vitest ok=${vitest.ok}`,
    );
  }
  return { summary, markdown, outDir };
}

function parseCliArgs(argv) {
  const opts = {};
  for (let i = 0; i < argv.length; i += 2) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (!flag.startsWith("--") || value === undefined) throw new Error(`Invalid argument: ${flag}`);
    const entry = CLI_FLAGS[flag];
    if (!entry) throw new Error(`Unknown flag: ${flag}`);
    const [key, convert] = entry;
    opts[key] = convert(value);
  }
  return opts;
}

if (import.meta.main) {
  const { markdown } = runShadowPlan(parseCliArgs(process.argv.slice(2)));
  process.stdout.write(markdown);
}

export {
  buildSummary,
  discoverVitestFiles,
  globToRegExp,
  loadVitestConfig,
  parseCliArgs,
  parseTimings,
  renderMarkdown,
  runPlannerCommand,
  runShadowPlan,
};

import { spawnSync } from "node:child_process";
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { diffBase } from "./pr-diff-scope.mts";
import {
  buildCargoFilterPlan,
  failClosed,
  parseTargetClause,
  sanitizeLine,
} from "./rust-cargo-test-plan-filter.mts";
import { isRustInput } from "./rust-input-scope.mts";

const ACTIVE_EVENTS = new Set(["pull_request", "merge_group"]);

function resolveChangedFiles({
  event,
  baseSha,
  headSha,
  root = process.cwd(),
  runGit = (args) =>
    spawnSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 }),
  resolveBase = diffBase,
}) {
  if (!baseSha || /^0+$/.test(baseSha) || !headSha)
    return { ok: false, reason: "missing-diff-range", files: [] };
  for (const sha of [baseSha, headSha]) {
    if (
      runGit(["cat-file", "-e", `${sha}^{commit}`]).status !== 0 &&
      runGit(["fetch", "--no-tags", "--depth=1", "origin", sha]).status !== 0
    ) {
      return { ok: false, reason: "missing-diff-range", files: [] };
    }
  }
  if (event === "pull_request") {
    for (let i = 0; runGit(["merge-base", baseSha, headSha]).status !== 0; i += 1) {
      if (
        i >= 4 ||
        runGit(["fetch", "--no-tags", "--deepen=300", "origin", baseSha, headSha]).status !== 0
      ) {
        return { ok: false, reason: "missing-diff-range", files: [] };
      }
    }
  }
  let base;
  try {
    base = resolveBase(event, baseSha, headSha);
  } catch {
    return { ok: false, reason: "missing-diff-range", files: [] };
  }
  const diff = runGit(["diff", "--no-renames", "--name-only", "-z", base, headSha]);
  if (diff.error || diff.status !== 0) return { ok: false, reason: "git-diff-failed", files: [] };
  const files = String(diff.stdout || "")
    .split("\0")
    .filter(Boolean)
    .filter(isRustInput);
  return files.length
    ? { ok: true, reason: "", files }
    : { ok: false, reason: "no-rust-inputs", files: [] };
}

function runCargoTestPlan({
  event,
  baseSha,
  headSha,
  cli = "target/debug/no-mistakes",
  root = process.cwd(),
  runGit,
  resolveBase,
  reportFailure = console.error,
  runPlanner = (cmd, args, opts) => spawnSync(cmd, args, opts),
  maxFilterLength,
}) {
  if (!ACTIVE_EVENTS.has(event)) return failClosed("event-unfiltered");
  const diff = resolveChangedFiles({ event, baseSha, headSha, root, runGit, resolveBase });
  if (!diff.ok) return failClosed(diff.reason);
  const tempDir = mkdtempSync(join(tmpdir(), "rust-cargo-plan-"));
  try {
    const listFile = join(tempDir, "changed-files.txt");
    writeFileSync(listFile, `${diff.files.join("\n")}\n`);
    const result = runPlanner(
      cli,
      [
        "tests",
        "plan",
        "cargo",
        "--root",
        root,
        "--format",
        "json",
        "--timeout",
        "90",
        "--lock-timeout",
        "0",
        "--changed-files",
        listFile,
      ],
      { env: process.env, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
    );
    if (result.error || result.status !== 0) {
      const detail = result.error?.message || result.stderr || `exit status ${result.status}`;
      reportFailure(`Cargo planner failed, running the full suite: ${sanitizeLine(detail)}`);
      return failClosed("planner-error");
    }
    try {
      return buildCargoFilterPlan(JSON.parse(String(result.stdout || "")), { maxFilterLength });
    } catch {
      return failClosed("planner-error");
    }
  } finally {
    rmSync(tempDir, { recursive: true, force: true });
  }
}

function main(argv = process.argv.slice(2), runner = runCargoTestPlan) {
  const opts = {};
  const map = {
    "--event": "event",
    "--base": "baseSha",
    "--head": "headSha",
    "--cli": "cli",
    "--root": "root",
    "--github-output": "githubOutput",
  };
  for (let i = 0; i < argv.length; i += 2) {
    const key = map[argv[i]];
    if (!key || i + 1 >= argv.length) throw new Error(`Invalid CLI argument: ${argv[i]}`);
    opts[key] = argv[i + 1];
  }
  const plan = runner(opts);
  if (opts.githubOutput) {
    const lines = [
      `active=${plan.active ? "true" : "false"}`,
      `lib-filter=${sanitizeLine(plan.libFilter)}`,
      `integration-filter=${sanitizeLine(plan.integrationFilter)}`,
      `fallback-reason=${sanitizeLine(plan.fallbackReason)}`,
    ];
    appendFileSync(opts.githubOutput, `${lines.join("\n")}\n`);
  }
  console.log(JSON.stringify(plan));
  return 0;
}

if (import.meta.main) process.exitCode = main();

export { buildCargoFilterPlan, main, parseTargetClause, resolveChangedFiles, runCargoTestPlan };

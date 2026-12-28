// Run all selected rules-group Cargo test crates in one invocation so shared
// opt-level=2 dependencies (such as no-mistakes-rule-kernel) compile once.

import { spawnSync } from "node:child_process";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { CRATE_JOBS } from "./rust-crate-scope.mts";

const SEPARATE_STEP_IDS = new Set(["ts-facts", "postgres", "invocation"]);

function rulesGroupJobs() {
  return CRATE_JOBS.filter(
    ({ job, stepId }) => job === "crate-tests" && stepId !== null && !SEPARATE_STEP_IDS.has(stepId),
  );
}

function selectedRuleCrates(env = process.env) {
  const isMergeGroup = env.GITHUB_EVENT_NAME === "merge_group";
  const crates = new Set();
  for (const { stepId, env: envName, crates: jobCrates } of rulesGroupJobs()) {
    if (stepId === "actions-rules" && isMergeGroup) continue;
    if (env[envName] !== "true") continue;
    for (const crate of jobCrates) crates.add(crate);
  }
  return [...crates].sort();
}

function buildCargoTestArgs(crates) {
  return ["test", "--locked", "--no-fail-fast", ...crates.flatMap((crate) => ["-p", crate])];
}

function runRulesCrateTests(env = process.env, spawn = spawnSync) {
  const crates = selectedRuleCrates(env);
  if (crates.length === 0) return 0;
  const args = buildCargoTestArgs(crates);
  console.log(`Running: cargo ${args.join(" ")}`);
  const result = spawn("cargo", args, { env, stdio: "inherit" });
  if (result.error) throw result.error;
  return result.status ?? 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  process.exit(runRulesCrateTests());
}

export { buildCargoTestArgs, rulesGroupJobs, runRulesCrateTests, selectedRuleCrates };

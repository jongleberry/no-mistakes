const mergeGroupRustJobs = new Set([
  "rust-tests-merge-group",
  "rust-tests-merge-group-integration",
  "rust-tests-merge-group-build",
  "rust-tests-merge-group-build-integration",
]);
const rustJobs = new Set(["docs-tests", ...mergeGroupRustJobs, "crate-tests", "napi-tests"]);
const crateJobEnv = {
  "napi-tests": "NAPI_REQUIRED",
};
const crateTestsEnvs = [
  "LOCKFILE_REQUIRED",
  "ACTIONS_RULES_REQUIRED",
  "INVOCATION_REQUIRED",
  "COMPLEXITY_REQUIRED",
  "COVERAGE_REQUIRED",
  "POSTGRES_REQUIRED",
  "QUEUES_RULES_REQUIRED",
  "TESTING_RULES_REQUIRED",
  "PLAYWRIGHT_REQUIRED",
  "IMPACTED_CHECKS_REQUIRED",
  "TSCONFIG_GATE_REQUIRED",
  "WORKFLOW_TOPOLOGY_REQUIRED",
  "DYNAMODB_REQUIRED",
  "RULE_KERNEL_REQUIRED",
  "TS_FACTS_REQUIRED",
];
const mergeGroupSkipped = new Set(["packages"]);
const docsOnlySkipped = new Set([
  "packages",
  "javascript-shards",
  "javascript-coverage",
  "linux-api-tests",
]);
const macosJobs = new Set(["native-rust-tests-macos", "native-api-tests-macos"]);
const windowsJobs = new Set(["native-test-build", "native-rust-tests", "native-api-tests"]);
const jobs = JSON.parse(process.env.RESULTS);
const event = process.env.MACOS_EVENT;

for (const [name, { result }] of Object.entries(jobs)) {
  if (result === "success") continue;
  const macos = macosJobs.has(name);
  const windows = windowsJobs.has(name);
  if (result === "skipped") {
    if (name === "javascript-coverage" && process.env.PATCH_REQUIRED === "false") continue;
    if (name === "docs-tests" && jobs.changes?.outputs?.["docs-contracts"] === "true") {
      console.error("Missing required docs contracts");
      process.exitCode = 1;
      continue;
    }
    if (rustJobs.has(name) && process.env.RUST_REQUIRED === "false") continue;
    if (crateJobEnv[name] && process.env[crateJobEnv[name]] === "false") continue;
    if (
      name === "crate-tests" &&
      crateTestsEnvs.every(
        (envName) =>
          (envName === "ACTIONS_RULES_REQUIRED" && event === "merge_group") ||
          process.env[envName] === "false",
      )
    )
      continue;
    if (mergeGroupRustJobs.has(name) && event === "pull_request") continue;
    if (
      name === "tests" &&
      (process.env.PATCH_REQUIRED === "false" ||
        (event === "pull_request" &&
          process.env.DOCS_ONLY === "true" &&
          process.env.RUST_REQUIRED === "false"))
    )
      continue;
    if (mergeGroupSkipped.has(name) && event === "merge_group") continue;
    if (
      event === "pull_request" &&
      jobs.changes?.outputs?.["internal-rust"] === "true" &&
      docsOnlySkipped.has(name) &&
      name !== "packages"
    )
      continue;
    if (docsOnlySkipped.has(name) && event === "pull_request" && process.env.DOCS_ONLY === "true")
      continue;
    if (macos && process.env.MACOS_REQUIRED === "false") continue;
    if (windows && process.env.WINDOWS_REQUIRED === "false") continue;
    if (
      name === "timeout-policy-browser-tests" &&
      process.env.TIMEOUT_POLICY_BROWSER_REQUIRED === "false"
    )
      continue;
  }
  console.error(`${name}: ${result}`);
  process.exitCode = 1;
}

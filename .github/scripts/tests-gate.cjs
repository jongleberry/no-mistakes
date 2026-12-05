const rustJobs = new Set([
  "docs-tests",
  "tests",
  "rust-tests-merge-group",
  "standalone-build",
  "standalone-shards",
  "standalone-pr",
  "lockfile-tests",
  "actions-rules-tests",
  "invocation-tests",
  "complexity-tests",
  "coverage-tests",
  "postgres-tests",
  "rule-kernel-tests",
  "napi-tests",
  "ts-facts-tests",
]);
const crateJobEnv = {
  "lockfile-tests": "LOCKFILE_REQUIRED",
  "actions-rules-tests": "ACTIONS_RULES_REQUIRED",
  "invocation-tests": "INVOCATION_REQUIRED",
  "complexity-tests": "COMPLEXITY_REQUIRED",
  "coverage-tests": "COVERAGE_REQUIRED",
  "postgres-tests": "POSTGRES_REQUIRED",
  "rule-kernel-tests": "RULE_KERNEL_REQUIRED",
  "napi-tests": "NAPI_REQUIRED",
  "ts-facts-tests": "TS_FACTS_REQUIRED",
};
const mergeGroupSkipped = new Set(["packages", "actions-rules-tests"]);
const macosJobs = new Set(["native-rust-tests-macos", "native-api-tests-macos"]);
const windowsJobs = new Set(["native-test-build", "native-rust-tests", "native-api-tests"]);
const jobs = JSON.parse(process.env.RESULTS);
const event = process.env.MACOS_EVENT;

for (const [name, { result }] of Object.entries(jobs)) {
  if (result === "success") continue;
  const macos = macosJobs.has(name);
  const windows = windowsJobs.has(name);
  if (result === "skipped") {
    if (
      (name === "coverage-patch" || name === "javascript-coverage") &&
      process.env.PATCH_REQUIRED === "false"
    )
      continue;
    if (rustJobs.has(name) && process.env.RUST_REQUIRED === "false") continue;
    if (crateJobEnv[name] && process.env[crateJobEnv[name]] === "false") continue;
    if (name === "rust-tests-merge-group" && event === "pull_request") continue;
    if (name === "tests" && event !== "pull_request") continue;
    if (mergeGroupSkipped.has(name) && event === "merge_group") continue;
    if (
      name === "standalone-pr" &&
      (event !== "pull_request" || process.env.STANDALONE_REQUIRED === "false")
    )
      continue;
    if (
      (name === "standalone-build" || name === "standalone-shards") &&
      (event === "pull_request" ||
        (event === "merge_group" && process.env.STANDALONE_REQUIRED === "false"))
    )
      continue;
    if (macos && process.env.MACOS_REQUIRED === "false") continue;
    if (windows && process.env.WINDOWS_REQUIRED === "false") continue;
  }
  console.error(`${name}: ${result}`);
  process.exitCode = 1;
}

// Prints the cargo package selection for uninstrumented Rust test jobs.
// COVERAGE_PACKAGES is null (whole workspace) or a JSON list of package names.
// See docs/development/ci-builds.md.

const { parseCoveragePackages } = require("./rust-crate-scope.cjs");

function packageArgs(value) {
  const packages = parseCoveragePackages(value);
  return packages ? packages.flatMap((name) => ["-p", name]) : ["--workspace"];
}

if (require.main === module) {
  process.stdout.write(`${packageArgs(process.env.COVERAGE_PACKAGES).join(" ")}\n`);
}

module.exports = { packageArgs };

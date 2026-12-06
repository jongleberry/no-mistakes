// Prints the cargo package selection for uninstrumented Rust test jobs.
// COVERAGE_PACKAGES is null (whole workspace) or a JSON list of package names.
// With --integration, packages without a bin or integration test target are dropped.
// With --doc, packages without a doctest-enabled library target are dropped.
// With --has-test-targets, prints yes or no: cargo rejects `--test '*'` when no selected
// package has an integration test target, so the caller then runs bins only.
// An empty package line means nothing is left to run. See docs/development/ci-builds.md.

const { execFileSync } = require("node:child_process");
const { parseCoveragePackages } = require("./rust-crate-scope.cjs");

const LIB_KINDS = new Set(["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"]);

function findPackage(metadata, name) {
  const pkg = metadata.packages.find((candidate) => candidate.name === name);
  if (!pkg) throw new Error(`Cargo metadata has no package ${name}`);
  return pkg;
}

function hasIntegrationTargets(metadata, name) {
  return findPackage(metadata, name).targets.some(
    ({ kind }) => kind.includes("bin") || kind.includes("test"),
  );
}

function hasDoctestTargets(metadata, name) {
  return findPackage(metadata, name).targets.some(
    ({ kind, doctest }) => doctest !== false && kind.some((entry) => LIB_KINDS.has(entry)),
  );
}

function hasTestTargets(value, metadata) {
  const packages = parseCoveragePackages(value);
  if (!packages) return true;
  return packages.some((name) =>
    metadata()
      .packages.find((pkg) => pkg.name === name)
      ?.targets.some(({ kind }) => kind.includes("test")),
  );
}

function packageArgs(value, { integration = false, doc = false, metadata } = {}) {
  if (integration && doc) throw new Error("Cannot combine --integration and --doc");
  const packages = parseCoveragePackages(value);
  if (!packages) return ["--workspace"];
  const selected = integration
    ? packages.filter((name) => hasIntegrationTargets(metadata(), name))
    : doc
      ? packages.filter((name) => hasDoctestTargets(metadata(), name))
      : packages;
  return selected.flatMap((name) => ["-p", name]);
}

function cargoMetadata() {
  const stdout = execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  return JSON.parse(stdout);
}

if (require.main === module) {
  const integration = process.argv.includes("--integration");
  const doc = process.argv.includes("--doc");
  let cached;
  const metadata = () => (cached ??= cargoMetadata());
  if (process.argv.includes("--has-test-targets")) {
    process.stdout.write(
      `${hasTestTargets(process.env.COVERAGE_PACKAGES, metadata) ? "yes" : "no"}\n`,
    );
  } else {
    const args = packageArgs(process.env.COVERAGE_PACKAGES, { integration, doc, metadata });
    process.stdout.write(`${args.join(" ")}\n`);
  }
}

module.exports = { hasTestTargets, packageArgs };

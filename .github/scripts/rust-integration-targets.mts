// Prints the integration test target names of one release validation phase, read from the
// source's own Cargo metadata so that a resumed release can validate an older tag.
// "rest" is every target without a phase of its own, so a new target runs there.
// An empty line means the source has no target for that phase.

import { execFileSync } from "node:child_process";

// Suites slow enough to need their own release step. See docs/development/release.md.
const DEDICATED_PHASES: Record<string, string[]> = {
  postgres: ["suite_cli_postgres"],
  queries: ["suite_cli_queries"],
  rules: ["suite_cli_rules"],
};

function integrationTargets(phase, metadata) {
  if (phase !== "rest" && !Object.hasOwn(DEDICATED_PHASES, phase))
    throw new Error(`Unknown integration phase: ${phase}`);
  const members = new Set(metadata.workspace_members);
  const names = metadata.packages
    .filter((pkg) => members.has(pkg.id))
    .flatMap((pkg) => pkg.targets)
    .filter((target) => target.kind.includes("test"))
    .map((target) => target.name);
  if (!names.length) throw new Error("Cargo workspace has no integration test targets");
  const dedicated = Object.values(DEDICATED_PHASES).flat();
  // Cargo selects a name in every package that has it, so list each name once.
  return [...new Set(names)]
    .filter((name) =>
      phase === "rest" ? !dedicated.includes(name) : DEDICATED_PHASES[phase].includes(name),
    )
    .sort();
}

if (import.meta.main) {
  const stdout = execFileSync(
    "cargo",
    ["metadata", "--locked", "--no-deps", "--format-version", "1"],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  const names = integrationTargets(process.argv[2], JSON.parse(stdout));
  process.stdout.write(`${names.join(" ")}\n`);
}

export { integrationTargets };

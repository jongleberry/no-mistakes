// no-mistakes-disable-file test-correspondence -- guards ast-grep rule YAML coverage across workspace Cargo crates.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { parse as parseYaml } from "yaml";
import { libraryShardCoverage } from "./standalone-shard-modules.mts";

const repoRoot = path.resolve(import.meta.dirname, "../..");

interface AstGrepRule {
  id: string;
  files?: string[];
  ignores?: string[];
}

const WORKSPACE_WIDE_RULES: ReadonlyArray<{
  id: string;
  exemptCrates: readonly string[];
}> = [
  { id: "no-ungated-directory-walk", exemptCrates: [] },
  { id: "no-unprepared-domain-fact-collection", exemptCrates: [] },
  { id: "no-process-spawn-in-file-loop", exemptCrates: [] },
  {
    id: "no-direct-oxc-parser",
    // Covered by no-direct-oxc-parser-owner.
    exemptCrates: ["crates/no-mistakes-ts-facts"],
  },
];

// Modules implementing test commands and configuration are production code.
const PRODUCTION_TESTS_PROBES = [
  "crates/no-mistakes/src/tests/plan.rs",
  "crates/no-mistakes-playwright/src/analysis/test_report.rs",
  "crates/no-mistakes-config/src/v2/schema/test_config.rs",
];

function globToRegExp(glob: string): RegExp {
  let out = "^";
  let i = 0;
  while (i < glob.length) {
    if (glob.startsWith("**/", i)) {
      out += "(?:.*/)?";
      i += 3;
    } else if (glob.startsWith("**", i)) {
      out += ".*";
      i += 2;
    } else if (glob[i] === "*") {
      out += "[^/]*";
      i += 1;
    } else if (glob[i] === "?") {
      out += "[^/]";
      i += 1;
    } else {
      out += glob[i].replace(/[.+^${}()|[\]\\]/g, "\\$&");
      i += 1;
    }
  }
  out += "$";
  return new RegExp(out);
}

function matchesAny(candidate: string, globs: readonly string[] | undefined): boolean {
  return (globs ?? []).some((glob) => globToRegExp(glob).test(candidate));
}

function readWorkspaceMembers(): string[] {
  const cargoToml = readFileSync(path.join(repoRoot, "Cargo.toml"), "utf8");
  const match = /\[workspace\][\s\S]*?members\s*=\s*\[([\s\S]*?)\]/.exec(cargoToml);
  assert.ok(match, "Cargo.toml must declare [workspace] members");
  return [...match[1].matchAll(/"([^"]+)"/g)].map((entry) => entry[1]);
}

function readRule(id: string): AstGrepRule {
  const raw = readFileSync(path.join(repoRoot, ".ast-grep/rules", `${id}.yml`), "utf8");
  return parseYaml(raw) as AstGrepRule;
}

function probeProductionPath(member: string): string {
  const libPath = path.join(repoRoot, member, "src/lib.rs");
  if (existsSync(libPath)) {
    return `${member}/src/lib.rs`;
  }
  return `${member}/src/main.rs`;
}

function isProductionPathCovered(candidate: string, rule: AstGrepRule): boolean {
  return matchesAny(candidate, rule.files) && !matchesAny(candidate, rule.ignores);
}

function findUncoveredCrates(
  members: readonly string[],
  rule: AstGrepRule,
  exemptCrates: readonly string[],
): string[] {
  const exempt = new Set(exemptCrates);
  const uncovered: string[] = [];
  for (const member of members) {
    if (exempt.has(member)) {
      continue;
    }
    const probe = probeProductionPath(member);
    if (!isProductionPathCovered(probe, rule)) {
      uncovered.push(member);
    }
  }
  return uncovered;
}

test("workspace-wide ast-grep rules cover every Cargo workspace crate and production src/tests modules", () => {
  const members = readWorkspaceMembers();
  assert.ok(members.includes("crates/no-mistakes-test-plan"));

  for (const { id, exemptCrates } of WORKSPACE_WIDE_RULES) {
    const rule = readRule(id);
    const uncovered = findUncoveredCrates(members, rule, exemptCrates);
    assert.deepEqual(
      uncovered,
      [],
      `ast-grep rule ${id} is missing workspace crate coverage for: ${uncovered.join(", ")}`,
    );

    for (const prodProbe of PRODUCTION_TESTS_PROBES) {
      assert.ok(
        isProductionPathCovered(prodProbe, rule),
        `ast-grep rule ${id} must keep production path ${prodProbe} in scope`,
      );
    }

    for (const member of members) {
      if (exemptCrates.includes(member)) {
        continue;
      }
      for (const testProbe of [
        `${member}/src/example_tests.rs`,
        `${member}/src/example_tests/case.rs`,
        `${member}/src/tests.rs`,
        `${member}/src/mod/tests/case.rs`,
        `${member}/src/test_support.rs`,
      ]) {
        assert.ok(
          matchesAny(testProbe, rule.ignores),
          `ast-grep rule ${id} must ignore test path ${testProbe}`,
        );
      }
    }
  }
});

test("coverage check rejects a rule that omits a workspace crate or hides crates/no-mistakes/src/tests/", () => {
  const members = ["crates/no-mistakes", "crates/no-mistakes-future"];
  assert.deepEqual(
    findUncoveredCrates(
      members,
      {
        id: "narrow-rule",
        files: ["crates/no-mistakes/src/**"],
      },
      [],
    ),
    ["crates/no-mistakes-future"],
  );
  assert.deepEqual(
    findUncoveredCrates(
      members,
      {
        id: "over-ignored-rule",
        files: ["crates/*/src/**"],
        ignores: ["crates/no-mistakes-future/src/**"],
      },
      [],
    ),
    ["crates/no-mistakes-future"],
  );
  assert.equal(
    isProductionPathCovered("crates/no-mistakes/src/tests/plan.rs", {
      id: "broad-tests-ignore",
      files: ["crates/*/src/**"],
      ignores: ["crates/*/src/**/tests/**"],
    }),
    false,
  );
});

test("production Rust modules avoid the tests_*.rs ast-grep ignore", () => {
  const hidden = new Set<string>();
  for (const member of readWorkspaceMembers()) {
    const srcDir = path.join(repoRoot, member, "src");
    for (const name of ["lib.rs", "main.rs"]) {
      const entry = path.join(srcDir, name);
      if (!existsSync(entry)) continue;
      const { incomplete, unresolved } = libraryShardCoverage(repoRoot, {
        srcDir,
        entry,
        onProductionFile(file: string) {
          if (path.basename(file).startsWith("tests_") && file.endsWith(".rs")) {
            hidden.add(path.relative(repoRoot, file));
          }
        },
      });
      assert.deepEqual([...incomplete, ...unresolved], []);
    }
  }
  assert.deepEqual([...hidden].sort(), []);
});

// no-mistakes-disable-file test-correspondence -- guards ast-grep rule YAML coverage across workspace Cargo crates.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { parse as parseYaml } from "yaml";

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
    } else {
      out += glob[i].replace(/[.+?^${}()|[\]\\]/g, "\\$&");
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
    if (!matchesAny(probe, rule.files) || matchesAny(probe, rule.ignores)) {
      uncovered.push(member);
    }
  }
  return uncovered;
}

test("workspace-wide ast-grep rules cover every Cargo workspace crate", () => {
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

test("findUncoveredCrates rejects a rule that omits a new workspace crate or ignores its source", () => {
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
});

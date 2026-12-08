// no-mistakes-disable-file test-correspondence: ESLint rule implementation lives in src/rules/test-no-nullish-tolerant-assertion.js
import { spawnSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { describe, expect, it } from "vitest";
import {
  languageOptionsFindings,
  oxlintFindings,
  snapshotCases,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, oxlintBin, plugin } from "./helpers.mjs";

const rule = "test-no-nullish-tolerant-assertion";
const repoRoot = resolve(__dirname, "../../..");
const fixtureDir = resolve(repoRoot, "test-cases/eslint-snippets/fixture", rule);

function languageOptionsFor(filename, { typed = true } = {}) {
  return {
    ecmaVersion: 2024,
    sourceType: "module",
    parser: tsParser,
    parserOptions: typed ? { projectService: true, tsconfigRootDir: dirname(filename) } : {},
  };
}

function runFixture(name, { typed = true, ruleId = rule } = {}) {
  const filename = resolve(fixtureDir, name);
  return languageOptionsFindings({
    code: fixture(`${rule}/${name}`),
    rule: ruleId,
    filename,
    languageOptions: languageOptionsFor(filename, { typed }),
  });
}

describe(rule, () => {
  it("snapshots typed and untyped diagnostics across all shapes and suppressions", async () => {
    const cases = [
      { name: "nullish-membership (typed)", file: "nullish-membership.test.ts", typed: true },
      { name: "nullish-membership (untyped)", file: "nullish-membership.test.ts", typed: false },
      { name: "nullish-disjunction (typed)", file: "nullish-disjunction.test.ts", typed: true },
      { name: "nullish-disjunction (untyped)", file: "nullish-disjunction.test.ts", typed: false },
      {
        name: "constructed-instanceof (typed)",
        file: "constructed-instanceof.test.ts",
        typed: true,
      },
      {
        name: "constructed-instanceof (untyped)",
        file: "constructed-instanceof.test.ts",
        typed: false,
      },
      { name: "resolves-not-to-throw (typed)", file: "resolves-not-to-throw.test.ts", typed: true },
      {
        name: "resolves-not-to-throw (untyped)",
        file: "resolves-not-to-throw.test.ts",
        typed: false,
      },
      {
        name: "resolves-not-to-throw jest (typed)",
        file: "resolves-not-to-throw-jest.test.ts",
        typed: true,
      },
      {
        name: "resolves-not-to-throw jest (untyped)",
        file: "resolves-not-to-throw-jest.test.ts",
        typed: false,
      },
      {
        name: "resolves-not-to-throw global (typed)",
        file: "resolves-not-to-throw-global.test.ts",
        typed: true,
      },
      {
        name: "resolves-not-to-throw global (untyped)",
        file: "resolves-not-to-throw-global.test.ts",
        typed: false,
      },
      { name: "same-call (typed)", file: "same-call.test.ts", typed: true },
      { name: "same-call (untyped)", file: "same-call.test.ts", typed: false },
      { name: "suppressions (typed)", file: "suppressions.test.ts", typed: true },
      { name: "suppressions (untyped)", file: "suppressions.test.ts", typed: false },
      { name: "suppressed-file (typed)", file: "suppressed-file.test.ts", typed: true },
      { name: "suppressed-file (untyped)", file: "suppressed-file.test.ts", typed: false },
    ].map(({ name, file, typed }) => ({
      name,
      file,
      rule,
      findings: runFixture(file, { typed }),
    }));

    const byName = Object.fromEntries(cases.map((item) => [item.name, item.findings]));
    expect(byName["nullish-membership (typed)"]).toEqual(byName["nullish-membership (untyped)"]);
    expect(byName["nullish-membership (typed)"].map((f) => f.messageId)).toEqual(
      Array(6).fill("nullish-membership"),
    );
    expect(byName["nullish-disjunction (typed)"]).toEqual(byName["nullish-disjunction (untyped)"]);
    expect(byName["nullish-disjunction (typed)"].map((f) => f.messageId)).toEqual(
      Array(8).fill("nullish-disjunction"),
    );
    expect(byName["constructed-instanceof (typed)"]).toEqual(
      byName["constructed-instanceof (untyped)"],
    );
    expect(byName["constructed-instanceof (typed)"].map((f) => f.messageId)).toEqual(
      Array(11).fill("constructed-instanceof"),
    );
    expect(byName["resolves-not-to-throw (typed)"]).toEqual(
      byName["resolves-not-to-throw (untyped)"],
    );
    expect(byName["resolves-not-to-throw (typed)"].map((f) => f.messageId)).toEqual(
      Array(5).fill("resolves-not-to-throw"),
    );
    expect(byName["resolves-not-to-throw jest (typed)"]).toEqual(
      byName["resolves-not-to-throw jest (untyped)"],
    );
    expect(byName["resolves-not-to-throw jest (typed)"].map((f) => f.messageId)).toEqual([
      "resolves-not-to-throw",
    ]);
    expect(byName["resolves-not-to-throw global (typed)"]).toEqual(
      byName["resolves-not-to-throw global (untyped)"],
    );
    expect(byName["resolves-not-to-throw global (typed)"].map((f) => f.messageId)).toEqual([
      "resolves-not-to-throw",
    ]);
    expect(byName["same-call (typed)"]).toEqual(byName["same-call (untyped)"]);
    expect(byName["same-call (typed)"].map((f) => f.messageId)).toEqual(
      Array(10).fill("same-call"),
    );
    expect(byName["suppressions (typed)"]).toEqual(byName["suppressions (untyped)"]);
    expect(byName["suppressions (typed)"].map((f) => [f.line, f.messageId])).toEqual([
      [13, "nullish-membership"],
      [16, "nullish-disjunction"],
    ]);
    expect(byName["suppressed-file (typed)"]).toEqual([]);
    expect(byName["suppressed-file (untyped)"]).toEqual([]);

    await expect(snapshotDocument(snapshotCases(cases))).toMatchFileSnapshot(
      "snapshots/test-no-nullish-tolerant-assertion.snap",
    );
  });

  it("matches ESLint diagnostics cleanly through Oxlint", () => {
    const files = [
      "nullish-membership.test.ts",
      "nullish-disjunction.test.ts",
      "constructed-instanceof.test.ts",
      "resolves-not-to-throw.test.ts",
      "resolves-not-to-throw-jest.test.ts",
      "resolves-not-to-throw-global.test.ts",
      "same-call.test.ts",
      "suppressions.test.ts",
      "suppressed-file.test.ts",
    ];
    const result = spawnSync(
      process.execPath,
      [
        oxlintBin,
        "--config",
        resolve(fixtureDir, ".oxlintrc.json"),
        "--format",
        "json",
        ...files.map((name) => resolve(fixtureDir, name)),
      ],
      { cwd: fixtureDir, encoding: "utf8", timeout: 10_000 },
    );
    expect(result.error, result.stderr).toBeUndefined();
    expect(result.status, result.stderr).toBe(1);
    expect(result.stderr.trim()).toBe("");

    const diagnostics = oxlintFindings(
      JSON.parse(result.stdout).diagnostics.filter((item) => item.code?.includes(rule)),
    );
    const countFor = (name) => diagnostics.filter((item) => item.file.endsWith(name)).length;
    expect(countFor("nullish-membership.test.ts")).toBe(6);
    expect(countFor("nullish-disjunction.test.ts")).toBe(8);
    expect(countFor("constructed-instanceof.test.ts")).toBe(11);
    expect(countFor("resolves-not-to-throw.test.ts")).toBe(5);
    expect(countFor("resolves-not-to-throw-jest.test.ts")).toBe(1);
    expect(countFor("resolves-not-to-throw-global.test.ts")).toBe(1);
    expect(countFor("same-call.test.ts")).toBe(10);
    expect(countFor("suppressions.test.ts")).toBe(2);
    expect(countFor("suppressed-file.test.ts")).toBe(0);

    for (const file of files) {
      const eslintPairs = runFixture(file, { typed: false }).map((f) => [f.line, f.message]);
      const oxlintPairs = diagnostics
        .filter((f) => f.file.endsWith(file))
        .map((f) => [f.line, f.message]);
      expect(oxlintPairs, file).toEqual(eslintPairs);
    }
  });

  it("is no longer reported by test-no-unfailable-assertion", () => {
    for (const file of [
      "nullish-membership.test.ts",
      "nullish-disjunction.test.ts",
      "constructed-instanceof.test.ts",
      "resolves-not-to-throw.test.ts",
      "resolves-not-to-throw-jest.test.ts",
      "resolves-not-to-throw-global.test.ts",
      "same-call.test.ts",
    ]) {
      expect(runFixture(file, { typed: true, ruleId: "test-no-unfailable-assertion" })).toEqual([]);
      expect(runFixture(file, { typed: false, ruleId: "test-no-unfailable-assertion" })).toEqual(
        [],
      );
    }
  });

  it("exports an opt-in rule disabled in both presets with no options", () => {
    const ruleDef = plugin.rules[rule];
    expect(ruleDef).toBeDefined();
    expect(ruleDef.meta.docs.recommended).toBe(false);
    expect(ruleDef.meta.fixable).toBeUndefined();
    expect(ruleDef.meta.schema).toEqual([]);
    expect(plugin.configs.recommended.rules[`no-mistakes/${rule}`]).toBeUndefined();
    expect(plugin.configs.strict.rules[`no-mistakes/${rule}`]).toBeUndefined();
  });
});

import { spawn, spawnSync } from "node:child_process";
import fs, { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { describe, expect, it, vi } from "vitest";
import {
  languageOptionsFindings,
  oxlintFindings,
  snapshotCases,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, getLinter, linterCwd, oxlintBin, plugin } from "./helpers.mjs";

const rule = "test-no-unfailable-assertion";
const repoRoot = resolve(__dirname, "../../..");
const fixtureDir = resolve(repoRoot, "test-cases/eslint-snippets/fixture", rule);
const oxlintTypeAwareDir = resolve(fixtureDir, "oxlint-type-aware");

function languageOptionsFor(filename, { typed = true, sourceType = "module" } = {}) {
  const isTypeScript = /\.[cm]?tsx?$/.test(filename);
  return {
    ecmaVersion: 2024,
    sourceType,
    ...(isTypeScript ? { parser: tsParser } : {}),
    parserOptions:
      typed && isTypeScript ? { projectService: true, tsconfigRootDir: dirname(filename) } : {},
  };
}

function runFixture(name, { typed = true, options, sourceType = "module" } = {}) {
  const filename = resolve(fixtureDir, name);
  return languageOptionsFindings({
    code: fixture(`${rule}/${name}`),
    rule,
    options: options === undefined ? undefined : [options],
    filename,
    languageOptions: languageOptionsFor(filename, { typed, sourceType }),
  });
}

function fixFixture(name, { typed = false, options, sourceType = "module" } = {}) {
  const filename = resolve(fixtureDir, name);
  const linter = getLinter(linterCwd(filename));
  const setting = options === undefined ? "error" : ["error", options];
  return linter.verifyAndFix(
    fixture(`${rule}/${name}`),
    {
      files: ["**"],
      languageOptions: languageOptionsFor(filename, { typed, sourceType }),
      plugins: { "no-mistakes": plugin },
      rules: { [`no-mistakes/${rule}`]: setting },
    },
    filename,
  );
}

describe(rule, () => {
  it("snapshots typed and untyped diagnostics across all diagnostic codes", async () => {
    const cases = [
      { name: "defined-by-type (typed)", file: "defined-by-type.test.ts", typed: true },
      { name: "defined-by-type (untyped)", file: "defined-by-type.test.ts", typed: false },
      { name: "same-value (typed)", file: "same-value.test.ts", typed: true },
      { name: "same-value (untyped)", file: "same-value.test.ts", typed: false },
      { name: "truthy-by-type (typed)", file: "truthy-by-type.test.ts", typed: true },
      { name: "truthy-by-type (untyped)", file: "truthy-by-type.test.ts", typed: false },
      { name: "non-negative-bound (typed)", file: "non-negative-bound.test.ts", typed: true },
      { name: "non-negative-bound (untyped)", file: "non-negative-bound.test.ts", typed: false },
      { name: "nullish-membership (typed)", file: "nullish-membership.test.ts", typed: true },
      { name: "nullish-membership (untyped)", file: "nullish-membership.test.ts", typed: false },
      { name: "nullish-disjunction (typed)", file: "nullish-disjunction.test.ts", typed: true },
      { name: "nullish-disjunction (untyped)", file: "nullish-disjunction.test.ts", typed: false },
      { name: "render-container (typed)", file: "render-container.test.ts", typed: true },
      { name: "render-container (untyped)", file: "render-container.test.ts", typed: false },
      { name: "null-returning-query (typed)", file: "null-returning-query.test.ts", typed: true },
      {
        name: "null-returning-query (untyped)",
        file: "null-returning-query.test.ts",
        typed: false,
      },
      {
        name: "null-returning typed adapter stays quiet",
        file: "null-returning-typed-adapter.test.ts",
        typed: true,
      },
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
      {
        name: "resolves-not-to-throw (typed)",
        file: "resolves-not-to-throw.test.ts",
        typed: true,
      },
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
      { name: "throwing-query (typed)", file: "throwing-query.test.ts", typed: true },
      { name: "throwing-query (untyped)", file: "throwing-query.test.ts", typed: false },
      { name: "query-like data (typed)", file: "query-like-data.test.ts", typed: true },
      { name: "query-like data (untyped)", file: "query-like-data.test.ts", typed: false },
      { name: "local query and expect helpers", file: "local-helpers.test.ts", typed: false },
      {
        name: "local helper advisory disabled",
        file: "local-helpers.test.ts",
        typed: false,
        options: { severities: { unanalyzable: "off" } },
      },
      { name: "discarded-locator (typed)", file: "discarded-locator.test.ts", typed: true },
      { name: "discarded-locator (untyped)", file: "discarded-locator.test.ts", typed: false },
      { name: "defined-then-deref (typed)", file: "defined-then-deref.test.ts", typed: true },
      { name: "defined-then-deref (untyped)", file: "defined-then-deref.test.ts", typed: false },
      { name: "suppressions (typed)", file: "suppressions.test.ts", typed: true },
      { name: "suppressed-file (typed)", file: "suppressed-file.test.ts", typed: true },
      {
        name: "commonjs and switch cases (untyped)",
        file: "commonjs.test.cjs",
        typed: false,
        sourceType: "commonjs",
      },
      {
        name: "severities promotes throwing-query to error",
        file: "throwing-query.test.ts",
        typed: true,
        options: { severities: { "throwing-query": "error" }, report: "error" },
      },
      {
        name: "severities disables throwing-query so defined-by-type catches it",
        file: "throwing-query.test.ts",
        typed: true,
        options: { severities: { "throwing-query": "off" } },
      },
      {
        name: "severities disables null-returning-query so defined-by-type catches it",
        file: "defined-by-type.test.ts",
        typed: true,
        options: { severities: { "null-returning-query": "off" } },
      },
      {
        name: "report advisory omits error-severity codes",
        file: "same-value.test.ts",
        typed: true,
        options: { report: "advisory" },
      },
      {
        name: "noUncheckedIndexedAccess reports in-bounds tuple and allows array/record",
        file: "unchecked-indexed-enabled/indexed.test.ts",
        typed: true,
      },
    ].map(({ name, file, typed, options, sourceType }) => ({
      name,
      file,
      rule,
      options,
      ...(sourceType ? { sourceType } : {}),
      findings: runFixture(file, { typed, options, sourceType }),
    }));

    const byName = Object.fromEntries(cases.map((item) => [item.name, item.findings]));
    expect(byName["defined-by-type (typed)"].map((f) => f.messageId)).toEqual([
      "defined-by-type",
      "defined-by-type",
      "null-returning-query",
      "null-returning-query",
      "defined-by-type",
      "defined-by-type",
      "defined-by-type",
    ]);
    expect(byName["defined-by-type (untyped)"].map((f) => f.messageId)).toEqual([
      "null-returning-query",
      "null-returning-query",
    ]);
    expect(
      byName["severities disables null-returning-query so defined-by-type catches it"].map(
        (f) => f.messageId,
      ),
    ).toEqual(Array(7).fill("defined-by-type"));
    expect(byName["same-value (typed)"]).toEqual(byName["same-value (untyped)"]);
    expect(byName["same-value (typed)"].map((f) => f.messageId)).toEqual([
      ...Array(13).fill("same-value"),
      "same-call",
    ]);
    expect(byName["truthy-by-type (typed)"].map((f) => f.messageId)).toEqual(
      Array(18).fill("truthy-by-type"),
    );
    expect(byName["truthy-by-type (untyped)"]).toEqual([]);
    expect(byName["non-negative-bound (typed)"]).toEqual(byName["non-negative-bound (untyped)"]);
    expect(byName["non-negative-bound (typed)"].map((f) => f.messageId)).toEqual(
      Array(9).fill("non-negative-bound"),
    );
    expect(byName["nullish-membership (typed)"]).toEqual(byName["nullish-membership (untyped)"]);
    expect(byName["nullish-membership (typed)"].map((f) => f.messageId)).toEqual(
      Array(6).fill("nullish-membership"),
    );
    expect(byName["nullish-disjunction (typed)"]).toEqual(byName["nullish-disjunction (untyped)"]);
    expect(byName["nullish-disjunction (typed)"].map((f) => f.messageId)).toEqual(
      Array(8).fill("nullish-disjunction"),
    );
    expect(byName["render-container (typed)"]).toEqual(byName["render-container (untyped)"]);
    expect(byName["render-container (typed)"].map((f) => f.messageId)).toEqual(
      Array(9).fill("render-container-in-document"),
    );
    expect(byName["null-returning-query (typed)"]).toEqual(
      byName["null-returning-query (untyped)"],
    );
    expect(byName["null-returning-query (typed)"].map((f) => f.messageId)).toEqual(
      Array(10).fill("null-returning-query"),
    );
    expect(byName["null-returning typed adapter stays quiet"]).toEqual([]);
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
    expect(byName["same-call (typed)"][0].message.startsWith("[advisory] ")).toBe(true);
    expect(byName["throwing-query (typed)"]).toEqual(byName["throwing-query (untyped)"]);
    expect(byName["throwing-query (typed)"].map((f) => f.messageId)).toEqual(
      Array(28).fill("throwing-query"),
    );
    expect(byName["throwing-query (typed)"][0].message.startsWith("[advisory] ")).toBe(true);
    expect(
      byName["severities promotes throwing-query to error"][0].message.startsWith("[advisory] "),
    ).toBe(false);
    expect(byName["query-like data (typed)"].map((f) => f.messageId)).toEqual([
      "defined-by-type",
      "truthy-by-type",
    ]);
    expect(byName["query-like data (untyped)"].map((f) => f.messageId)).toEqual(["unanalyzable"]);
    expect(byName["local query and expect helpers"].map((f) => f.messageId)).toEqual([
      ...Array(7).fill("unanalyzable"),
      "throwing-query",
      ...Array(7).fill("unanalyzable"),
    ]);
    expect(byName["local helper advisory disabled"].map((f) => f.messageId)).toEqual([
      "throwing-query",
    ]);
    expect(byName["discarded-locator (typed)"].map((f) => f.messageId)).toEqual(
      Array(9).fill("discarded-locator"),
    );
    expect(byName["discarded-locator (untyped)"]).toEqual([]);
    expect(byName["defined-then-deref (typed)"]).toEqual(byName["defined-then-deref (untyped)"]);
    expect(byName["defined-then-deref (typed)"].map((f) => f.messageId)).toEqual(
      Array(11).fill("defined-then-deref"),
    );
    expect(byName["suppressions (typed)"].map((f) => f.line)).toEqual([12, 15]);
    expect(byName["suppressed-file (typed)"]).toEqual([]);
    expect(byName["report advisory omits error-severity codes"].map((f) => f.messageId)).toEqual([
      "same-call",
    ]);
    expect(
      byName["noUncheckedIndexedAccess reports in-bounds tuple and allows array/record"].map(
        (f) => [f.line, f.messageId],
      ),
    ).toEqual([[9, "defined-by-type"]]);

    await expect(snapshotDocument(snapshotCases(cases))).toMatchFileSnapshot(
      "snapshots/test-no-unfailable-assertion.snap",
    );
  });

  it("snapshots throwing-query autofixes with and without jest-dom, async, and non-async cases", async () => {
    const drop = fixFixture("autofix-drop-wrapper.test.ts");
    const directImport = fixFixture("autofix-jest-dom-import.test.ts");
    const matchersOnly = fixFixture("autofix-jest-dom-matchers-only.test.ts");
    const cjsRequire = fixFixture("autofix-jest-dom-require.test.cjs", { sourceType: "commonjs" });
    const setupFile = fixFixture("jest-dom-setup/setup-fixture.test.ts");
    const composed = fixFixture("jest-dom-composed/composed.test.ts", {
      options: { jestDomSetup: true },
    });
    const overrideDisabled = fixFixture("jest-dom-setup/setup-fixture.test.ts", {
      options: { jestDomSetup: false },
    });
    const commentedSetup = fixFixture("jest-dom-commented/commented-setup.test.ts");
    const pkgSetup = fixFixture("jest-dom-pkg/pkg-setup.test.ts");
    const typedSetup = fixFixture("jest-dom-typed/typed-jest-dom.test.ts", { typed: true });
    const inlineInput = getLinter(process.cwd()).verifyAndFix(
      fixture(`${rule}/jest-dom-commented/commented-setup.test.ts`),
      {
        files: ["**"],
        languageOptions: languageOptionsFor("input.ts", { typed: false }),
        plugins: { "no-mistakes": plugin },
        rules: { [`no-mistakes/${rule}`]: "error" },
      },
      "<input>",
    );

    expect(drop.fixed).toBe(true);
    expect(drop.messages.map((m) => [m.line, m.messageId])).toEqual([
      [23, "throwing-query"],
      [27, "throwing-query"],
      [28, "throwing-query"],
      [29, "throwing-query"],
      [32, "throwing-query"],
      [36, "throwing-query"],
      [41, "throwing-query"],
      [49, "throwing-query"],
    ]);

    expect(directImport.fixed).toBe(true);
    expect(directImport.messages.map((m) => [m.line, m.messageId])).toEqual([
      [30, "throwing-query"],
      [31, "throwing-query"],
      [35, "throwing-query"],
    ]);

    expect(matchersOnly.fixed).toBe(true);
    expect(matchersOnly.output).not.toContain("toBeInTheDocument");
    expect(cjsRequire.fixed).toBe(true);
    expect(cjsRequire.messages).toEqual([]);
    expect(setupFile.fixed).toBe(true);
    expect(setupFile.messages).toEqual([]);
    expect(composed.output).toContain("toBeInTheDocument()");
    expect(overrideDisabled.output).not.toContain("toBeInTheDocument()");
    expect(commentedSetup.fixed).toBe(true);
    expect(commentedSetup.messages).toEqual([]);
    expect(commentedSetup.output).not.toContain("toBeInTheDocument");
    expect(inlineInput.fixed).toBe(true);
    expect(inlineInput.output).not.toContain("toBeInTheDocument");
    expect(pkgSetup.fixed).toBe(true);
    expect(pkgSetup.messages).toEqual([]);
    expect(typedSetup.fixed).toBe(true);
    expect(typedSetup.messages).toEqual([]);

    await expect(
      snapshotDocument({
        dropWrapper: { output: drop.output, remainingLines: drop.messages.map((m) => m.line) },
        jestDomImport: {
          output: directImport.output,
          remainingLines: directImport.messages.map((m) => m.line),
        },
        jestDomMatchersOnly: { output: matchersOnly.output },
        jestDomRequire: { output: cjsRequire.output },
        jestDomSetupFile: { output: setupFile.output },
        jestDomComposedConfig: { output: composed.output },
        jestDomOverrideDisabled: { output: overrideDisabled.output },
        jestDomCommentedSetup: { output: commentedSetup.output },
        jestDomPackageJson: { output: pkgSetup.output },
        jestDomTypeSetup: { output: typedSetup.output },
      }),
    ).toMatchFileSnapshot("snapshots/test-no-unfailable-assertion-autofix.snap");
  });

  it("skips type-based checks when noResolve, strictNullChecks=false, or TS node map misses", () => {
    const filename = resolve(fixtureDir, "defined-by-type.test.ts");
    const code = fixture(`${rule}/defined-by-type.test.ts`);
    const makeParser = (transform) => ({
      parseForESLint(source, parserOptions) {
        const parsed = tsParser.parseForESLint(source, parserOptions);
        return { ...parsed, services: transform(parsed.services) };
      },
    });
    const variants = [
      (services) => ({
        ...services,
        program: {
          ...services.program,
          getCompilerOptions: () => ({ ...services.program.getCompilerOptions(), noResolve: true }),
          getTypeChecker: () => services.program.getTypeChecker(),
        },
      }),
      (services) => ({
        ...services,
        program: {
          ...services.program,
          getCompilerOptions: () => ({
            ...services.program.getCompilerOptions(),
            strict: false,
            strictNullChecks: false,
          }),
          getTypeChecker: () => services.program.getTypeChecker(),
        },
      }),
      (services) => ({
        ...services,
        esTreeNodeToTSNodeMap: { get: () => undefined },
      }),
    ];
    for (const transform of variants) {
      const findings = languageOptionsFindings({
        code,
        rule,
        options: [{ severities: { "null-returning-query": "off" } }],
        filename,
        languageOptions: {
          ecmaVersion: 2024,
          sourceType: "module",
          parser: makeParser(transform),
          parserOptions: { projectService: true, tsconfigRootDir: dirname(filename) },
        },
      });
      expect(findings).toEqual([]);
    }
  });

  it("runs untyped shapes cleanly through Oxlint", () => {
    const result = spawnSync(
      process.execPath,
      [
        oxlintBin,
        "--config",
        resolve(fixtureDir, ".oxlintrc.json"),
        "--format",
        "json",
        resolve(fixtureDir, "same-value.test.ts"),
        resolve(fixtureDir, "non-negative-bound.test.ts"),
        resolve(fixtureDir, "nullish-membership.test.ts"),
        resolve(fixtureDir, "nullish-disjunction.test.ts"),
        resolve(fixtureDir, "render-container.test.ts"),
        resolve(fixtureDir, "null-returning-query.test.ts"),
        resolve(fixtureDir, "constructed-instanceof.test.ts"),
        resolve(fixtureDir, "resolves-not-to-throw.test.ts"),
        resolve(fixtureDir, "resolves-not-to-throw-jest.test.ts"),
        resolve(fixtureDir, "resolves-not-to-throw-global.test.ts"),
        resolve(fixtureDir, "same-call.test.ts"),
        resolve(fixtureDir, "throwing-query.test.ts"),
        resolve(fixtureDir, "local-helpers.test.ts"),
        resolve(fixtureDir, "defined-then-deref.test.ts"),
        resolve(fixtureDir, "suppressed-file.test.ts"),
      ],
      { cwd: fixtureDir, encoding: "utf8", timeout: 10_000 },
    );
    expect(result.error, result.stderr).toBeUndefined();
    expect(result.status, result.stderr).toBe(1);
    const diagnostics = oxlintFindings(
      JSON.parse(result.stdout).diagnostics.filter((item) => item.code?.includes(rule)),
    );
    const countFor = (name) => diagnostics.filter((item) => item.file.endsWith(name)).length;
    expect(countFor("same-value.test.ts")).toBe(14);
    expect(countFor("non-negative-bound.test.ts")).toBe(9);
    expect(countFor("nullish-membership.test.ts")).toBe(6);
    expect(countFor("nullish-disjunction.test.ts")).toBe(8);
    expect(countFor("render-container.test.ts")).toBe(9);
    expect(countFor("null-returning-query.test.ts")).toBe(10);
    expect(countFor("constructed-instanceof.test.ts")).toBe(11);
    expect(countFor("resolves-not-to-throw.test.ts")).toBe(5);
    expect(countFor("resolves-not-to-throw-jest.test.ts")).toBe(1);
    expect(countFor("resolves-not-to-throw-global.test.ts")).toBe(1);
    expect(countFor("same-call.test.ts")).toBe(10);
    expect(countFor("throwing-query.test.ts")).toBe(28);
    expect(countFor("local-helpers.test.ts")).toBe(15);
    expect(countFor("defined-then-deref.test.ts")).toBe(11);
    expect(countFor("suppressed-file.test.ts")).toBe(0);
    const notices = result.stderr
      .trim()
      .split("\n")
      .filter((line) => line.includes(`no-mistakes/${rule}`));
    expect(notices).toHaveLength(1);
  });

  it("snapshots issue #6039 probe under typed ESLint and Oxlint --type-aware", async () => {
    const eslintFindings = runFixture("oxlint-type-aware/probe.test.mts", { typed: true });
    expect(eslintFindings.map((f) => [f.line, f.messageId])).toEqual([
      [16, "defined-by-type"],
      [17, "truthy-by-type"],
      [19, "defined-by-type"],
    ]);

    const runTypeAware = (configName, files) =>
      spawnSync(
        process.execPath,
        [
          oxlintBin,
          "--type-aware",
          "--config",
          resolve(oxlintTypeAwareDir, configName),
          "--format",
          "json",
          ...files.map((name) => resolve(oxlintTypeAwareDir, name)),
        ],
        { cwd: repoRoot, encoding: "utf8", timeout: 15_000 },
      );

    const defaultRun = runTypeAware(".oxlintrc.json", [
      "probe.test.mts",
      "throwing-query-direct.test.ts",
      "throwing-query-bound.test.ts",
    ]);
    expect(defaultRun.error, defaultRun.stderr).toBeUndefined();
    expect(defaultRun.status, defaultRun.stderr).toBe(1);
    const defaultDiags = oxlintFindings(
      JSON.parse(defaultRun.stdout).diagnostics.filter((item) => item.code?.includes(rule)),
    );
    expect(defaultDiags.filter((d) => d.file.endsWith("probe.test.mts"))).toEqual([]);
    expect(defaultDiags).toHaveLength(2);
    expect(defaultRun.stderr.trim().split("\n")).toHaveLength(1);
    expect(defaultRun.stderr).toContain("defined-by-type, truthy-by-type, discarded-locator");

    const syntacticOnlyRun = runTypeAware(".oxlintrc-syntactic-only.json", ["probe.test.mts"]);
    expect(syntacticOnlyRun.error, syntacticOnlyRun.stderr).toBeUndefined();
    expect(syntacticOnlyRun.status, syntacticOnlyRun.stderr).toBe(0);
    expect(syntacticOnlyRun.stderr).toBe("");
    const syntacticOnlyDiags = oxlintFindings(
      JSON.parse(syntacticOnlyRun.stdout).diagnostics.filter((item) => item.code?.includes(rule)),
    );
    expect(syntacticOnlyDiags).toEqual([]);

    await expect(
      snapshotDocument({
        eslintTypedProbe: eslintFindings,
        oxlintTypeAwareDefault: {
          diagnostics: defaultDiags,
          stderr: defaultRun.stderr.trim(),
        },
        oxlintTypeAwareSyntacticOnly: {
          diagnostics: syntacticOnlyDiags,
          stderr: syntacticOnlyRun.stderr.trim(),
        },
      }),
    ).toMatchFileSnapshot("snapshots/test-no-unfailable-assertion-oxlint-type-aware.snap");
  });

  it("snapshots throwing-query autofixes under Oxlint --type-aware --fix", async () => {
    const runFixCase = (configName) => {
      const tempDir = mkdtempSync(join(tmpdir(), "nm-oxlint-fix-6039-"));
      try {
        for (const name of [
          "tsconfig.json",
          "ambient.d.ts",
          "throwing-query-direct.test.ts",
          "throwing-query-bound.test.ts",
        ]) {
          copyFileSync(resolve(oxlintTypeAwareDir, name), join(tempDir, name));
        }
        const directPath = join(tempDir, "throwing-query-direct.test.ts");
        const boundPath = join(tempDir, "throwing-query-bound.test.ts");
        const result = spawnSync(
          process.execPath,
          [
            oxlintBin,
            "--type-aware",
            "--fix",
            "--config",
            resolve(oxlintTypeAwareDir, configName),
            "--format",
            "json",
            directPath,
            boundPath,
          ],
          { cwd: repoRoot, encoding: "utf8", timeout: 15_000 },
        );
        expect(result.error, result.stderr).toBeUndefined();
        const remaining = oxlintFindings(
          JSON.parse(result.stdout)
            .diagnostics.filter((item) => item.code?.includes(rule))
            .map((item) => ({ ...item, filename: basename(item.filename) })),
        );
        return {
          status: result.status,
          stderr: result.stderr.trim().replace(/\r\n/g, "\n"),
          remaining,
          directOutput: readFileSync(directPath, "utf8").replace(/\r\n/g, "\n"),
          boundOutput: readFileSync(boundPath, "utf8").replace(/\r\n/g, "\n"),
        };
      } finally {
        rmSync(tempDir, { recursive: true, force: true });
      }
    };

    const withoutJestDom = runFixCase(".oxlintrc.json");
    expect(withoutJestDom.status).toBe(1);
    expect(withoutJestDom.directOutput).toContain('screen.getByText("x");');
    expect(withoutJestDom.boundOutput).toContain("expect(button).toBeDefined();");
    expect(withoutJestDom.remaining.map((d) => [d.file, d.line])).toEqual([
      ["throwing-query-bound.test.ts", 7],
    ]);
    expect(withoutJestDom.stderr.split("\n")).toHaveLength(1);

    const withJestDom = runFixCase(".oxlintrc-jest-dom.json");
    expect(withJestDom.status).toBe(0);
    expect(withJestDom.directOutput).toContain(
      'expect(screen.getByText("x")).toBeInTheDocument();',
    );
    expect(withJestDom.boundOutput).toContain("expect(button).toBeInTheDocument();");
    expect(withJestDom.remaining).toEqual([]);
    expect(withJestDom.stderr.split("\n")).toHaveLength(1);

    await expect(
      snapshotDocument({
        defaultConfig: withoutJestDom,
        jestDomSetupConfig: withJestDom,
      }),
    ).toMatchFileSnapshot("snapshots/test-no-unfailable-assertion-oxlint-autofix.snap");
  });

  it("notifies once per Oxlint createOnce run and tolerates stderr write failures", async () => {
    const ruleDef = plugin.rules[rule];
    const makeContext = (opts = [], parserServices = {}) => ({
      options: opts,
      filename: "probe.test.ts",
      sourceCode: {
        parserServices,
        getAllComments: () => [],
      },
      report: () => {},
    });

    const writeSpy = vi.spyOn(fs, "writeSync").mockImplementation(() => 0);
    try {
      const ctx = makeContext();
      const hooks = ruleDef.createOnce(ctx);
      hooks.before();
      hooks.before();
      hooks.CallExpression({
        type: "CallExpression",
        callee: { type: "Identifier", name: "foo" },
        arguments: [],
      });
      hooks.ExpressionStatement({
        type: "ExpressionStatement",
        expression: { type: "Identifier", name: "x" },
      });
      hooks["Program:exit"]({ body: [] });
      hooks["BlockStatement:exit"]({ body: [] });
      hooks["SwitchCase:exit"]({ consequent: [] });
      hooks.after();
      hooks["Program:exit"]({ body: [] });
      expect(writeSpy).toHaveBeenCalledTimes(1);
      expect(writeSpy.mock.calls[0][0]).toBe(2);

      writeSpy.mockClear();
      const disabledHooks = ruleDef.createOnce(
        makeContext([
          {
            severities: {
              "defined-by-type": "off",
              "truthy-by-type": "off",
              "discarded-locator": "off",
            },
          },
        ]),
      );
      disabledHooks.before();
      disabledHooks.after();
      expect(writeSpy).not.toHaveBeenCalled();

      const typedHooks = ruleDef.createOnce(
        makeContext([], {
          program: {
            getCompilerOptions: () => ({ strict: true }),
            getTypeChecker: () => ({}),
          },
          esTreeNodeToTSNodeMap: new WeakMap(),
        }),
      );
      typedHooks.before();
      typedHooks.after();
      expect(writeSpy).not.toHaveBeenCalled();

      writeSpy.mockImplementation(() => {
        const err = new Error("EPIPE");
        err.code = "EPIPE";
        throw err;
      });
      const failingHooks = ruleDef.createOnce(makeContext());
      expect(() => failingHooks.before()).not.toThrow();
      failingHooks.after();
    } finally {
      writeSpy.mockRestore();
    }

    // Real subprocess regression: closing the stderr pipe must not abort Oxlint on clean input.
    const exit = await new Promise((resolveExit, rejectExit) => {
      const child = spawn(
        process.execPath,
        [
          oxlintBin,
          "--type-aware",
          "--config",
          resolve(oxlintTypeAwareDir, ".oxlintrc.json"),
          "--format",
          "json",
          resolve(oxlintTypeAwareDir, "probe.test.mts"),
        ],
        { cwd: repoRoot, stdio: ["ignore", "pipe", "pipe"] },
      );
      let stdout = "";
      child.stdout.setEncoding("utf8");
      child.stdout.on("data", (chunk) => {
        stdout += chunk;
      });
      child.stderr.destroy();
      child.on("error", rejectExit);
      child.on("close", (code, signal) => resolveExit({ code, signal, stdout }));
    });
    expect(exit.signal).toBeNull();
    expect(exit.code).toBe(0);
    expect(JSON.parse(exit.stdout).diagnostics).toEqual([]);
  });

  it("exports an opt-in fixable rule with per-code severity schema", () => {
    expect(plugin.rules[rule]).toBeDefined();
    expect(plugin.rules[rule].meta.fixable).toBe("code");
    expect(plugin.configs.recommended.rules[`no-mistakes/${rule}`]).toBeUndefined();
    expect(plugin.configs.strict.rules[`no-mistakes/${rule}`]).toBeUndefined();
    expect(Object.keys(plugin.rules[rule].meta.schema[0].properties.severities.properties)).toEqual(
      [
        "defined-by-type",
        "same-value",
        "truthy-by-type",
        "non-negative-bound",
        "nullish-membership",
        "nullish-disjunction",
        "render-container-in-document",
        "null-returning-query",
        "constructed-instanceof",
        "resolves-not-to-throw",
        "same-call",
        "throwing-query",
        "unanalyzable",
        "discarded-locator",
        "defined-then-deref",
      ],
    );
    expect(plugin.rules[rule].meta.schema[0].properties.report.enum).toEqual([
      "all",
      "error",
      "advisory",
    ]);
  });
});

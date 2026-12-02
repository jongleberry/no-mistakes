import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { Module } from "node:module";
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { fixtureFile as sessionFixtureFile } from "./async-source-session-shared.mjs";
import {
  oxlintFindings,
  pluginFindings,
  snapshotCases,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, plugin, require } from "./helpers.mjs";

const { dispatchBrowserCallArg } = require("../src/rules/playwright-browser-helpers");
const { createHelperCalleeResolver } = require("../src/rules/playwright-browser-helper-resolve");

const rule = "playwright-no-browser-new-page";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", rule);
const oxlintBin = resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint");

function eslintCase(name, file, options, sourceType = "module", useRealPath = false) {
  const filename = useRealPath ? resolve(fixtureRoot, file) : file;
  return {
    name,
    file,
    rule,
    ...(options === undefined ? {} : { options }),
    ...(sourceType === "module" ? {} : { sourceType }),
    findings: pluginFindings(
      fixture(`${rule}/${file}`),
      rule,
      options,
      filename,
      {},
      sourceType,
    ).map((item) => ({ ...item, file })),
  };
}

function oxlintOn(files) {
  return spawnSync(
    process.execPath,
    [
      resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(fixtureRoot, ".oxlintrc.json"),
      "--format",
      "json",
      ...files.map((file) => resolve(fixtureRoot, file)),
    ],
    { encoding: "utf8" },
  );
}

describe(rule, () => {
  it("snapshots ESLint and Oxlint diagnostics", async () => {
    const oxlintFiles = [
      "direct-and-aliases.spec.ts",
      "allowed.spec.ts",
      "unanalyzable.spec.ts",
      "custom-options.spec.ts",
      "suppressions.spec.ts",
      "suppressed-file.spec.ts",
      "helpers-follow.spec.ts",
      "helpers-untraced.spec.ts",
    ];
    const oxlintResult = oxlintOn(oxlintFiles);
    assert.equal(oxlintResult.status, 1, oxlintResult.stderr);
    assert.equal(oxlintResult.stdout.includes("Error running JS plugin"), false);
    const oxlintParsed = JSON.parse(oxlintResult.stdout).diagnostics.filter((entry) =>
      entry.code?.includes(rule),
    );
    const oxlintByFile = oxlintFiles.map((file) => ({
      name: file,
      file,
      rule,
      findings: oxlintFindings(
        oxlintParsed.filter((entry) => entry.filename?.endsWith(file)),
        file,
      ),
    }));

    const cases = [
      eslintCase("direct and aliased calls", "direct-and-aliases.spec.ts", {
        fixtureName: "appPage",
      }),
      eslintCase("allowed browser and non-Playwright usage", "allowed.spec.ts"),
      eslintCase("unanalyzable default finding mode", "unanalyzable.spec.ts"),
      eslintCase("unanalyzable ignore mode", "unanalyzable.spec.ts", {
        unanalyzable: "ignore",
      }),
      eslintCase("custom fixture and registration package", "custom-options.spec.ts", {
        fixtureName: "appPage",
        browserFixtureName: "customBrowser",
        registrationPackages: ["./fixtures"],
      }),
      eslintCase("custom diagnostic message", "custom-options.spec.ts", {
        registrationPackages: ["./fixtures"],
        message: "Use the shared appPage fixture from ./fixtures.",
      }),
      eslintCase("line and next-line suppressions", "suppressions.spec.ts"),
      eslintCase("file-level suppression", "suppressed-file.spec.ts"),
      eslintCase("commonjs require provenance", "commonjs.spec.cjs", undefined, "script"),
      eslintCase(
        "resolved helper following",
        "helpers-follow.spec.ts",
        { fixtureName: "appPage" },
        "module",
        true,
      ),
      eslintCase(
        "resolved helper following with unanalyzable ignored",
        "helpers-follow.spec.ts",
        { fixtureName: "appPage", unanalyzable: "ignore" },
        "module",
        true,
      ),
      eslintCase(
        "untraced test with resolved helper",
        "helpers-untraced.spec.ts",
        { fixtureName: "appPage" },
        "module",
        true,
      ),
    ];

    expect(
      cases.find((item) => item.name === "allowed browser and non-Playwright usage").findings,
    ).toEqual([]);
    expect(cases.find((item) => item.name === "unanalyzable ignore mode").findings).toEqual([]);
    expect(cases.find((item) => item.name === "file-level suppression").findings).toEqual([]);
    expect(
      cases
        .find((item) => item.name === "line and next-line suppressions")
        .findings.map((f) => f.line),
    ).toEqual([7]);
    expect(
      cases.find((item) => item.name === "commonjs require provenance").findings.map((f) => f.line),
    ).toEqual([6, 10, 14, 18]);
    expect(
      cases
        .find((item) => item.name === "untraced test with resolved helper")
        .findings.map((f) => f.line),
    ).toEqual([12, 16]);
    expect(
      cases
        .find((item) => item.name === "resolved helper following with unanalyzable ignored")
        .findings.every((f) => f.messageId === "helperBrowserNewPage"),
    ).toBe(true);

    await expect(
      snapshotDocument({
        eslint: snapshotCases(cases),
        oxlint: snapshotCases(oxlintByFile),
      }),
    ).toMatchFileSnapshot("snapshots/playwright-no-browser-new-page.snap");
  });

  it("rejects invalid configuration options and stays out of presets", () => {
    const code = fixture(`${rule}/allowed.spec.ts`);
    for (const invalid of [
      { fixtureName: "" },
      { fixtureName: "   " },
      { browserFixtureName: "" },
      { registrationPackages: [""] },
      { registrationPackages: ["./fixtures", "./fixtures"] },
      { unanalyzable: "warn" },
      { message: "" },
      { unknownOption: true },
    ]) {
      assert.throws(() => pluginFindings(code, rule, invalid, "allowed.spec.ts"));
    }
    assert.ok(plugin.rules[rule]);
    assert.equal(plugin.configs.recommended.rules[`no-mistakes/${rule}`], undefined);
    assert.equal(plugin.configs.strict.rules[`no-mistakes/${rule}`], undefined);
  });

  it("handles edge-case exports, barrels, cycles, IIFEs, depth limits, and spreads", () => {
    const file = "helpers-edge-cases.spec.ts";
    const findings = pluginFindings(
      fixture(`${rule}/${file}`),
      rule,
      { fixtureName: "appPage" },
      resolve(fixtureRoot, file),
    );
    const byLine = new Map(findings.map((item) => [item.line, item]));
    expect(byLine.get(45)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(45)?.message).toContain("`defaultLocalDirty`");
    expect(byLine.get(46)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(46)?.message).toContain("`anonDefault`");
    expect(byLine.get(47)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(47)?.message).toContain("`quotedDirty`");
    expect(byLine.get(48)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(49)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(50)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(50)?.message).toContain("`monitored.openRawPage`");
    expect(byLine.get(51)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(51)?.message).toContain("`namedIife`");
    expect(byLine.get(54)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(54)?.message).toContain("`<anonymous>`");
    expect(byLine.has(56)).toBe(false);

    for (const line of [
      58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 69, 70, 71, 72, 73, 78, 79, 80, 81, 82, 84, 88, 89,
      90,
    ]) {
      expect(byLine.get(line)?.messageId, `line ${line}`).toBe("unanalyzable");
    }
    expect(byLine.get(67)?.message).toContain("exceeding analysis depth");
    expect(byLine.get(82)?.message).toContain("exceeding analysis depth");
    expect(byLine.get(84)?.message).toContain("exceeding analysis budget");
    expect(byLine.has(68)).toBe(false);
    expect(byLine.has(74)).toBe(false);
    expect(byLine.has(75)).toBe(false);
    expect(byLine.has(83)).toBe(false);
    expect(byLine.has(85)).toBe(false);
    expect(byLine.get(86)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(86)?.message).toContain("`opaqueAndDirty`");
    expect(byLine.get(87)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(87)?.message).toContain("`dirtyAndOpaque`");
    expect(findings.filter((item) => item.line === 86)).toHaveLength(1);
    expect(findings.filter((item) => item.line === 87)).toHaveLength(1);
    expect(findings.filter((item) => item.line === 88)).toHaveLength(1);
  });

  it("works in Oxlint even when @typescript-eslint/parser is unavailable (TS fallback parser)", () => {
    const result = spawnSync(
      process.execPath,
      [
        "--require",
        sessionFixtureFile("profile.cjs"),
        oxlintBin,
        "--threads",
        "1",
        "--config",
        resolve(fixtureRoot, ".oxlintrc.json"),
        "--format",
        "json",
        resolve(fixtureRoot, "helpers-untraced.spec.ts"),
        resolve(fixtureRoot, "helpers-follow.spec.ts"),
      ],
      {
        cwd: fixtureRoot,
        encoding: "utf8",
        env: {
          ...process.env,
          NODE_OPTIONS: "",
          SOURCE_SESSION_PARSER_ABSENT: "true",
        },
      },
    );
    assert.equal(result.status, 1, result.stderr);
    assert.equal(result.stdout.includes("Error running JS plugin"), false, result.stdout);
    const diagnostics = JSON.parse(result.stdout).diagnostics.filter((entry) =>
      entry.code?.includes(rule),
    );
    const untraced = diagnostics.filter((d) => d.filename.endsWith("helpers-untraced.spec.ts"));
    expect(untraced.map((d) => d.labels[0].span.line)).toEqual([12, 16]);
    const follow = diagnostics.filter((d) => d.filename.endsWith("helpers-follow.spec.ts"));
    expect(follow.some((d) => d.message.includes("Helper `outerDirty -> openRawPage`"))).toBe(true);
    expect(follow.some((d) => d.labels[0].span.line >= 47 && d.labels[0].span.line <= 72)).toBe(
      false,
    );
  });

  it("falls back to unanalyzable when TypeScript tooling is unavailable or noResolve is set", () => {
    const load = Module._load;
    const peer = vi.spyOn(Module, "_load").mockImplementation(function (name, ...args) {
      if (name === "typescript") throw new Error("Peer unavailable");
      return load.call(this, name, ...args);
    });
    try {
      const file = "helpers-untraced.spec.ts";
      const findings = pluginFindings(
        fixture(`${rule}/${file}`),
        rule,
        { fixtureName: "appPage" },
        resolve(fixtureRoot, file),
      );
      expect(findings.map((f) => f.line)).toEqual([6, 12, 16]);
    } finally {
      peer.mockRestore();
    }

    const noResolveContext = {
      filename: resolve(fixtureRoot, "helpers-follow.spec.ts"),
      sourceCode: {
        parserServices: { program: { getCompilerOptions: () => ({ noResolve: true }) } },
        getScope: () => ({
          variables: [
            {
              name: "withMonitoredPage",
              defs: [
                {
                  type: "ImportBinding",
                  node: {
                    type: "ImportSpecifier",
                    imported: { name: "withMonitoredPage" },
                  },
                  parent: { source: { value: "./helpers/monitored-page" } },
                },
              ],
              references: [],
            },
          ],
          upper: null,
        }),
      },
    };
    const resolveCallee = createHelperCalleeResolver(noResolveContext, { sources: null });
    assert.equal(
      resolveCallee({ type: "Identifier", name: "withMonitoredPage" }, noResolveContext),
      null,
    );
    assert.equal(
      resolveCallee(
        {
          type: "MemberExpression",
          computed: false,
          object: { type: "Identifier", name: "ns" },
          property: { type: "Identifier", name: "fn" },
        },
        {
          ...noResolveContext,
          sourceCode: {
            ...noResolveContext.sourceCode,
            getScope: () => ({
              variables: [
                {
                  name: "ns",
                  defs: [
                    {
                      type: "ImportBinding",
                      node: { type: "ImportNamespaceSpecifier" },
                      parent: { source: { value: "./helpers/monitored-page" } },
                    },
                  ],
                  references: [],
                },
              ],
              upper: null,
            }),
          },
        },
      ),
      null,
    );
  });

  it("handles defensive guard branches in dispatchBrowserCallArg and createOnce", () => {
    const expr = { type: "Identifier", name: "browser" };
    assert.equal(
      dispatchBrowserCallArg(
        expr,
        { type: "CallExpression", callee: expr, arguments: [] },
        null,
        () => {},
      ),
      false,
    );
    assert.equal(
      dispatchBrowserCallArg(
        expr,
        { type: "CallExpression", callee: { type: "Identifier", name: "fn" }, arguments: [] },
        { followCall: () => null },
        () => {},
      ),
      false,
    );
    const ruleDef = plugin.rules[rule];
    assert.equal(typeof ruleDef.createOnce, "function");
  });
});

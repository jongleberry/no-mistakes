import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
  oxlintFindings,
  pluginFindings,
  snapshotCases,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, plugin, require } from "./helpers.mjs";

const { dispatchBrowserCallArg } = require("../src/rules/playwright-browser-helpers");

const rule = "playwright-no-browser-new-page";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", rule);

function eslintCase(name, file, options, sourceType = "module") {
  return {
    name,
    file,
    rule,
    ...(options === undefined ? {} : { options }),
    ...(sourceType === "module" ? {} : { sourceType }),
    findings: pluginFindings(fixture(`${rule}/${file}`), rule, options, file, {}, sourceType),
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
      "declare-function-valid.spec.ts",
      "unanalyzable.spec.ts",
      "custom-options.spec.ts",
      "suppressions.spec.ts",
      "suppressed-file.spec.ts",
      "helpers-required.spec.cjs",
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
      eslintCase("body-less callback declarations", "declare-function-valid.spec.ts"),
      eslintCase("wrapped registrar with imported callbacks", "wrapped-imported-callbacks.spec.ts"),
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
      eslintCase("required helpers", "helpers-required.spec.cjs", undefined, "script"),
      eslintCase("commonjs require provenance", "commonjs.spec.cjs", undefined, "script"),
      eslintCase("same-file and imported helper handling", "helpers-follow.spec.ts", {
        fixtureName: "appPage",
      }),
      eslintCase("same-file helpers with unanalyzable ignored", "helpers-follow.spec.ts", {
        fixtureName: "appPage",
        unanalyzable: "ignore",
      }),
      eslintCase("untraced test with imported and same-file helpers", "helpers-untraced.spec.ts", {
        fixtureName: "appPage",
      }),
    ];

    expect(
      cases.find((item) => item.name === "allowed browser and non-Playwright usage").findings,
    ).toEqual([]);
    expect(
      cases
        .find((item) => item.name === "wrapped registrar with imported callbacks")
        .findings.map((finding) => finding.line),
    ).toEqual([16]);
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
        .find((item) => item.name === "untraced test with imported and same-file helpers")
        .findings.map((f) => f.line),
    ).toEqual([30, 34]);
    expect(
      cases
        .find((item) => item.name === "same-file helpers with unanalyzable ignored")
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

  it("handles edge-case same-file helpers, import shapes, depth/budget bounds, and multi-arg ranking", () => {
    const file = "helpers-edge-cases.spec.ts";
    const findings = pluginFindings(
      fixture(`${rule}/${file}`),
      rule,
      { fixtureName: "appPage" },
      file,
    );
    const byLine = new Map(findings.map((item) => [item.line, item]));
    expect(byLine.get(309)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(310)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(311)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(311)?.message).toContain("`namedIife`");
    expect(byLine.get(314)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(314)?.message).toContain("`<anonymous>`");
    expect(byLine.has(316)).toBe(false);
    expect(byLine.has(317)).toBe(false);

    for (const line of [
      319, 320, 321, 322, 323, 324, 325, 326, 329, 330, 331, 332, 334, 336, 340, 341, 343, 346,
    ]) {
      expect(byLine.get(line)?.messageId, `line ${line}`).toBe("unanalyzable");
    }
    expect(byLine.get(326)?.message).toContain("exceeding analysis depth");
    expect(byLine.get(334)?.message).toContain("exceeding analysis depth");
    expect(byLine.get(336)?.message).toContain("exceeding analysis budget");
    expect(byLine.has(327)).toBe(false);
    expect(byLine.has(328)).toBe(false);
    expect(byLine.has(333)).toBe(false);
    expect(byLine.has(335)).toBe(false);
    expect(byLine.has(337)).toBe(false);
    expect(byLine.has(342)).toBe(false);
    expect(byLine.has(344)).toBe(false);
    expect(byLine.has(345)).toBe(false);
    expect(byLine.get(338)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(338)?.message).toContain("`opaqueAndDirty`");
    expect(byLine.get(339)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(339)?.message).toContain("`dirtyAndOpaque`");
    expect(findings.filter((item) => item.line === 338)).toHaveLength(1);
    expect(findings.filter((item) => item.line === 339)).toHaveLength(1);
    expect(findings.filter((item) => item.line === 340)).toHaveLength(1);
    expect(byLine.has(385)).toBe(false);
    expect(byLine.get(386)?.messageId).toBe("unanalyzable");
    expect(byLine.get(386)?.message).toContain("dynamic `arguments` or `eval`");
    expect(byLine.get(387)?.messageId).toBe("unanalyzable");
    expect(byLine.get(387)?.message).toContain("dynamic `arguments` or `eval`");
    expect(byLine.has(388)).toBe(false);
    expect(byLine.get(389)?.messageId).toBe("helperBrowserNewPage");
    expect(byLine.get(389)?.message).toContain("`hopLocal3`");
  });

  it("handles defensive guard branches in dispatchBrowserCallArg", () => {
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
  });
});

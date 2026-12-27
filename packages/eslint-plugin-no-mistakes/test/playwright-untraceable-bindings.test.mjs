import assert from "node:assert/strict";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { pluginFindings, snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

function caseFor(rule, file) {
  const code = fixture(`${rule}/${file}`);
  return {
    name: `${rule} ${file}`,
    file,
    rule,
    findings: pluginFindings(code, rule, undefined, file),
  };
}

describe("untraceable Playwright bindings and attributes", () => {
  const cases = [
    caseFor("playwright-no-browser-new-page", "timeout.test.ts"),
    caseFor("playwright-no-browser-new-page", "untraceable-import-equals.spec.ts"),
    caseFor("playwright-no-browser-new-page", "untraceable-reexport.spec.ts"),
    caseFor("playwright-no-browser-new-page", "untraceable-suppressed.spec.ts"),
    caseFor("playwright-consistent-attribute", "untraceable.tsx"),
    caseFor("playwright-consistent-attribute", "untraceable-suppressed.tsx"),
    caseFor("playwright-consistent-attribute", "component-spreads.tsx"),
    caseFor("playwright-consistent-attribute", "own-props-spreads.tsx"),
    caseFor("playwright-defaults", "untraceable.tsx"),
    caseFor("playwright-defaults", "ordinary-prop-spreads.tsx"),
    caseFor("playwright-defaults", "untraceable-suppressed.tsx"),
  ];

  function ids(name) {
    return cases
      .find((item) => item.name === name)
      .findings.map((finding) => [finding.line, finding.messageId]);
  }

  it("reports untraceable test bindings and hidden attributes", () => {
    assert.deepEqual(ids("playwright-no-browser-new-page timeout.test.ts"), [[4, "unanalyzable"]]);
    assert.deepEqual(ids("playwright-no-browser-new-page untraceable-import-equals.spec.ts"), [
      [3, "unanalyzable"],
    ]);
    assert.deepEqual(ids("playwright-no-browser-new-page untraceable-reexport.spec.ts"), [
      [11, "unanalyzable"],
      [15, "unanalyzable"],
      [23, "unanalyzable"],
      [25, "unanalyzable"],
    ]);
    assert.deepEqual(ids("playwright-no-browser-new-page untraceable-suppressed.spec.ts"), [
      [8, "unanalyzable"],
    ]);
    const direct = pluginFindings(
      fixture("playwright-no-browser-new-page/direct-and-aliases.spec.ts"),
      "playwright-no-browser-new-page",
      undefined,
      "direct-and-aliases.spec.ts",
    );
    assert.ok(direct.some((finding) => finding.messageId === "noBrowserNewPage"));
    assert.deepEqual(ids("playwright-consistent-attribute untraceable.tsx"), [
      [4, "unanalyzable"],
      [5, "unanalyzable"],
      [6, "attribute"],
    ]);
    assert.deepEqual(ids("playwright-consistent-attribute component-spreads.tsx"), [
      [10, "unanalyzable"],
      [11, "unanalyzable"],
      [12, "unanalyzable"],
      [13, "unanalyzable"],
    ]);
    assert.deepEqual(ids("playwright-consistent-attribute own-props-spreads.tsx"), [
      [129, "attribute"],
      [133, "unanalyzable"],
      [137, "unanalyzable"],
      [143, "unanalyzable"],
      [150, "unanalyzable"],
      [158, "unanalyzable"],
      [162, "unanalyzable"],
      [166, "unanalyzable"],
      [170, "unanalyzable"],
      [175, "unanalyzable"],
      [181, "unanalyzable"],
      [187, "unanalyzable"],
      [192, "unanalyzable"],
      [197, "unanalyzable"],
      [202, "unanalyzable"],
      [209, "unanalyzable"],
      [216, "unanalyzable"],
      [221, "unanalyzable"],
      [226, "unanalyzable"],
      [231, "unanalyzable"],
      [236, "unanalyzable"],
      [241, "unanalyzable"],
      [248, "unanalyzable"],
      [253, "unanalyzable"],
      [258, "unanalyzable"],
      [265, "unanalyzable"],
      [272, "unanalyzable"],
      [275, "unanalyzable"],
      [282, "unanalyzable"],
      [285, "unanalyzable"],
      [288, "unanalyzable"],
    ]);
    assert.deepEqual(ids("playwright-consistent-attribute untraceable-suppressed.tsx"), [
      [6, "unanalyzable"],
    ]);
    assert.deepEqual(ids("playwright-defaults untraceable.tsx"), [[6, "unanalyzable"]]);
    assert.deepEqual(ids("playwright-defaults ordinary-prop-spreads.tsx"), [
      [12, "unanalyzable"],
      [14, "unanalyzable"],
    ]);
    assert.deepEqual(ids("playwright-defaults untraceable-suppressed.tsx"), [[8, "unanalyzable"]]);
  });

  it("snapshots the untraceable diagnostics", async () => {
    await expect(snapshotDocument(snapshotCases(cases))).toMatchFileSnapshot(
      resolve(__dirname, "snapshots/playwright-untraceable-bindings.snap"),
    );
  });
});

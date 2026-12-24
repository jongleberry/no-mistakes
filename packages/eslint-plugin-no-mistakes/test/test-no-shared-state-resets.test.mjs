import { expect, it } from "vitest";
import { compareMarkedSnippets, pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const rule = "test-no-shared-state";
const dir = `${rule}/resets`;
const files = [
  "cart.test.ts",
  "cart-without-hook.test.ts",
  "fresh-values.test.ts",
  "hooks.test.ts",
  "before-all.test.ts",
  "uncertain-hooks.test.ts",
  "shared-values.test.ts",
  "local-values.test.ts",
  "concurrent.test.ts",
  "value-forms.test.ts",
  "taken-values.test.ts",
  "required-values.test.js",
  "grouped-values.test.ts",
  "filled-values.test.ts",
  "later-values.test.ts",
  "every-value.test.ts",
  "every-test.test.ts",
  "runner.spec.mjs",
];

it("treats a value assigned before every test as a reset", async () => {
  const cases = compareMarkedSnippets({ rule, dir, files });
  for (const { expected, reported } of cases) expect(reported).toEqual(expected);
  await expect(snapshotDocument(cases)).toMatchFileSnapshot(
    "snapshots/test-no-shared-state-resets.snap",
  );
}, 30_000);

it("never counts a beforeAll assignment as a reset", () => {
  const source = fixture(`${dir}/before-all.test.ts`);
  const lines = (option) =>
    pluginFindings(source, rule, option, "before-all.test.ts").map((finding) => finding.line);
  expect(lines({ allowBeforeAllAssignments: false })).toEqual([12, 22]);
  expect(lines({ allowBeforeAllAssignments: true })).toEqual([12, 22]);
});

// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { expect, it } from "vitest";
import { pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const rule = "pagination-no-exact-limit-has-next";
const name = "slice-sources.mjs";
const options = { rowProperties: ["rows"], literalFetchSizes: true };

it("snapshots slice caps and slice sources after an exact fetch", async () => {
  const file = `test-cases/eslint-snippets/fixture/${rule}/${name}`;
  const findings = pluginFindings(fixture(`${rule}/${name}`), rule, options, file);
  // Larger caps, successive larger caps, a conditional smaller cap, a cap written before a
  // hoisted helper, caps grown back to the compared size, unknown growth, a fall-through
  // append, repeated or indirect growth, a caught throw, a finally comparison, and a
  // comparison inside the catch report; smaller caps even after a known append, the tightest
  // of successive caps, removing splices, a branch that appends and returns, caught throws
  // whose handler cannot reach the check, and foreign lists stay silent.
  expect(findings.map(({ line }) => line)).toEqual([
    4, 29, 41, 49, 56, 70, 76, 88, 105, 113, 122, 131, 140, 193,
  ]);
  await expect(snapshotDocument([{ file, options, findings }])).toMatchFileSnapshot(
    `snapshots/${rule}-slices.snap`,
  );
});

it("snapshots slice caps in try blocks and switch cases", async () => {
  const rows = ["slice-try.mjs", "slice-switch.mjs"].map((fixtureName) => {
    const file = `test-cases/eslint-snippets/fixture/${rule}/${fixtureName}`;
    return {
      file,
      options,
      findings: pluginFindings(fixture(`${rule}/${fixtureName}`), rule, options, file),
    };
  });
  // Guaranteed caps in a no-catch try and in the same switch case stay silent. Caps that a
  // catch, condition, different case, or intervening append can skip or invalidate still report.
  expect(rows.map(({ findings }) => findings.map(({ line }) => line))).toEqual([
    [14, 24, 33],
    [17, 29, 40],
  ]);
  await expect(snapshotDocument(rows)).toMatchFileSnapshot(`snapshots/${rule}-control-flow.snap`);
});

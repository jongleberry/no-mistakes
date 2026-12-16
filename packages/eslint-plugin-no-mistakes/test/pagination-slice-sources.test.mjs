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
  // A larger cap, successive larger caps and a conditional smaller cap and a cap written before a hoisted helper report; a smaller cap,
  // the tightest of successive caps and a foreign list stay silent.
  expect(findings.map(({ line }) => line)).toEqual([4, 29, 41, 49, 56]);
  await expect(snapshotDocument([{ file, options, findings }])).toMatchFileSnapshot(
    `snapshots/${rule}-slices.snap`,
  );
});

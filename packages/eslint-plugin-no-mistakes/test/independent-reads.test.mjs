import { expect, it } from "vitest";
import { pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const rule = "no-sequential-independent-awaits";
const options = {
  readCallees: ["list", "page", "count"].map((imported) => ({ source: "./catalog", imported })),
  handleNames: ["client"],
};

it("counts configured imports across plain declarations and inside returns", async () => {
  const findings = pluginFindings(fixture(`${rule}/reads.mjs`), rule, options);
  expect(findings).toHaveLength(3);
  await expect(snapshotDocument(findings)).toMatchFileSnapshot("snapshots/independent-reads.snap");
});

it("leaves ordered, dependent and unknown operations alone", () => {
  expect(pluginFindings(fixture(`${rule}/ordered.mjs`), rule, options)).toEqual([]);
});

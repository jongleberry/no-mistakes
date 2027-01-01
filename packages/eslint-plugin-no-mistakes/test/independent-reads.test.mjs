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

it("counts independent destructuring reads with object and array patterns", async () => {
  const findings = pluginFindings(fixture(`${rule}/patterns.mjs`), rule, options);
  expect(findings.map(({ line }) => line)).toEqual([4, 11]);
  await expect(snapshotDocument(findings)).toMatchFileSnapshot(
    "snapshots/independent-patterns.snap",
  );
});

it("stops at destructuring dependencies, defaults, computed keys and non-awaits", () => {
  expect(pluginFindings(fixture(`${rule}/pattern-boundaries.mjs`), rule, options)).toEqual([]);
});

it("skips loops, callbacks and uncertain dependencies only in read mode", () => {
  const input = fixture(`${rule}/control-flow.mjs`);
  expect(pluginFindings(input, rule, options)).toEqual([]);
  expect(pluginFindings(input, rule, {}).map(({ line }) => line)).toEqual([5, 13, 39]);
});

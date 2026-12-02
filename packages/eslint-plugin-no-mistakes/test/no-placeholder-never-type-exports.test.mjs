import { expect, it } from "vitest";
import { pluginFindings, snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const rule = "no-placeholder-never-type-exports";
const file = "ts-object-recall/placeholder-types.ts";

it("keeps cross-module type re-exports quiet and keeps a same-file never export", async () => {
  const findings = pluginFindings(fixture(file), rule, undefined, file);
  expect(findings.map((finding) => [finding.line, finding.messageId])).toEqual([
    [1, "placeholder"],
    [3, "placeholder"],
    [15, "placeholder"],
    [26, "placeholder"],
    [28, "placeholder"],
    [32, "placeholder"],
    [38, "placeholder"],
  ]);
  const ambientFile = "ts-object-recall/ambient-placeholder-types.d.ts";
  const ambientFindings = pluginFindings(fixture(ambientFile), rule, undefined, ambientFile);
  expect(ambientFindings.map((finding) => [finding.line, finding.messageId])).toEqual([
    [8, "placeholder"],
    [13, "placeholder"],
  ]);
  const barrelFile = "ts-object-recall/barrel-type-reexports.ts";
  const barrelFindings = pluginFindings(fixture(barrelFile), rule, undefined, barrelFile);
  expect(barrelFindings.map((finding) => [finding.line, finding.messageId])).toEqual([
    [6, "placeholder"],
  ]);
  await expect(
    snapshotDocument(
      snapshotCases([
        {
          name: "same-file never stays a placeholder and cross-module re-exports are quiet",
          file,
          findings,
          rule,
        },
        {
          name: "barrel type re-exports are quiet and a same-file never alias is reported",
          file: barrelFile,
          findings: barrelFindings,
          rule,
        },
        {
          name: "ambient modules resolve aliases in their own scope",
          file: ambientFile,
          findings: ambientFindings,
          rule,
        },
      ]),
    ),
  ).toMatchFileSnapshot("snapshots/no-placeholder-never-type-exports.snap");
});

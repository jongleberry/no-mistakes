import { expect, it } from "vitest";
import { pluginFindings, snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const adapter = "postgres-no-executor-adapter";
const transaction = "postgres-no-manual-transaction";
const options = { importSpecifier: "@example/db", executorNames: ["read"] };

function readCase(rule, source, option, name = source) {
  const file = source.split("/").at(-1);
  const findings = pluginFindings(fixture(source), rule, option, file);
  return { name, rule, file, findings };
}

it("preserves executor findings under each unanalyzable policy and recognizes CommonJS type queries", async () => {
  const mixed = `${adapter}/mixed-proven-and-opaque.ts`;
  const cases = [
    ...["ignore", "advise", "report"].map((policy) =>
      readCase(adapter, mixed, { ...options, unanalyzable: policy }, policy),
    ),
    readCase(transaction, "postgres-scoped/commonjs-typeof-executors.ts", options),
  ];
  expect(cases[0].findings.map(({ line }) => line)).toEqual([6, 7, 8, 9, 10]);
  expect(cases[1].findings).toEqual(cases[2].findings);
  expect(cases[3].findings.map(({ line }) => line)).toEqual([6, 7]);
  await expect(snapshotDocument(snapshotCases(cases))).toMatchFileSnapshot(
    "snapshots/postgres-executor-evidence.snap",
  );
});

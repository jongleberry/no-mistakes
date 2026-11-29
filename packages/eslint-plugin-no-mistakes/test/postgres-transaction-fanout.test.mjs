import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

it("reports only simultaneous calls using one configured transaction executor", async () => {
  const code = fixture("postgres-transaction-fanout/options.ts");
  const selected = { importSpecifier: "@example/db" };
  const diagnostics = snapshotSuite(
    "postgres-no-unbounded-query-fanout",
    { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
    {
      valid: [{ code, options: [selected] }],
      invalid: [
        { code, options: [{ ...selected, transactionCallbackNames: ["withTransaction"] }] },
      ],
    },
  );
  await expect(snapshotDocument(diagnostics)).toMatchFileSnapshot(
    "snapshots/postgres-transaction-fanout.snap",
  );
});

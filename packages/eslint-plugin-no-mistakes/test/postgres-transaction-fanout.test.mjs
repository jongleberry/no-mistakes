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
      valid: [
        { code, options: [selected] },
        { code, options: [{ executorNames: [], transactionCallbackNames: ["withTransaction"] }] },
      ],
      invalid: [
        { code, options: [{ ...selected, transactionCallbackNames: ["withTransaction"] }] },
      ],
    },
  );
  await expect(snapshotDocument(diagnostics)).toMatchFileSnapshot(
    "snapshots/postgres-transaction-fanout.snap",
  );
});

it("reports unresolved transaction wrappers for batches with two queries", async () => {
  const code = fixture("postgres-transaction-fanout/unresolved.ts");
  const options = { importSpecifier: "@example/db", transactionCallbackNames: ["withTransaction"] };
  const diagnostics = snapshotSuite(
    "postgres-no-unbounded-query-fanout",
    { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
    {
      valid: [{ code, options: [{ ...options, unanalyzable: "ignore" }] }],
      invalid: [{ code, options: [options] }],
    },
  );
  await expect(snapshotDocument(diagnostics)).toMatchFileSnapshot(
    "snapshots/postgres-transaction-fanout-unresolved.snap",
  );
});

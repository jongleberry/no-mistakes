import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

it("reports only configured executor drains with no other exit", async () => {
  const code = fixture("no-unbounded-drain-loop/drains.ts");
  const diagnostics = snapshotSuite(
    "no-unbounded-drain-loop",
    { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
    {
      valid: [
        {
          code,
          options: [{ importSpecifier: "@example/db", executorNames: [], unanalyzable: "ignore" }],
        },
      ],
      invalid: [
        { code, options: [{ importSpecifier: "@example/db" }] },
        { code, options: [{ importSpecifier: "@example/db", unanalyzable: "ignore" }] },
      ],
    },
  );
  await expect(snapshotDocument(diagnostics)).toMatchFileSnapshot(
    "snapshots/no-unbounded-drain-loop.snap",
  );
});

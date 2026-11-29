import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

it("retains the diagnostics of wrapped static keys, values, and slot props", async () => {
  const filename = "app/wrapped-literal-consumers.tsx";
  const code = fixture(`ts-import-wrappers/${filename}`);
  const languageOptions = { parser: tsParser, sourceType: "module" };
  const cases = [
    ["await-array-methods"],
    ["nextjs-no-manual-script-tags", { allowInlineScriptIds: ["reports-theme"] }],
    ["nextjs-static-fetch-method"],
    ["playwright-require-interactive-test-id", { interactiveComponents: ["Button"] }],
  ];
  const suites = Object.fromEntries(
    cases.map(([rule, option]) => [
      rule,
      snapshotSuite(rule, languageOptions, {
        invalid: [{ code, filename, ...(option ? { options: [option] } : {}) }],
      }),
    ]),
  );
  await expect(snapshotDocument(suites)).toMatchFileSnapshot(
    "snapshots/static-literal-wrapper-consumers.snap",
  );
});

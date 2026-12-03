// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

it("snapshots click consumption and expired navigations in promise groups", async () => {
  const rule = "playwright-assert-after-navigation";
  const path = `${rule}/concurrent-confirmation.spec.ts`;
  const filename = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", path);
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        { invalid: [{ code: fixture(path), filename }] },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-navigation-concurrency.snap");
});

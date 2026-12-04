// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, plugin } from "./helpers.mjs";

const rule = "playwright-no-voided-locator";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

function spec(name) {
  const path = `${rule}/${name}.spec.ts`;
  return { code: fixture(path), filename: resolve(fixtureRoot, path) };
}

it("snapshots diagnostics for discarded Playwright locators", async () => {
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        {
          valid: [spec("accepted"), spec("suppressed"), spec("suppressed-file")],
          invalid: [spec("void-test-id"), spec("forms"), spec("helpers"), spec("branch-chain")],
        },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-no-voided-locator.snap");
});

it("keeps the rule opt-in", () => {
  expect(plugin.rules[rule].meta.docs.recommended).toBe(false);
  expect(plugin.configs.recommended.rules).not.toHaveProperty(`no-mistakes/${rule}`);
  expect(plugin.configs.strict.rules).not.toHaveProperty(`no-mistakes/${rule}`);
});

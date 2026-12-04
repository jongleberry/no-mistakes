// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

const rule = "playwright-assert-after-navigation";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

function spec(name) {
  const path = `${rule}/${name}.spec.ts`;
  return { code: fixture(path), filename: resolve(fixtureRoot, path) };
}

it("snapshots missing web-first assertions after navigation", async () => {
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        {
          valid: [
            spec("aria-snapshot"),
            spec("suppressed"),
            spec("suppressed-file"),
            spec("external-valid"),
            spec("multitab-asserted"),
            spec("nested-group-review"),
            spec("described-locator"),
            spec("branch-group-valid"),
          ],
          invalid: [
            spec("aria-snapshot-missing"),
            spec("direct"),
            spec("wrapped-step"),
            spec("external-invalid"),
            spec("actions"),
            spec("helpers"),
            spec("binding-regressions"),
            spec("object-writes"),
            spec("assignment-target"),
            spec("undefined-properties"),
            spec("forwarded-undefined"),
            spec("fixtures"),
            spec("budget"),
            spec("budget-file"),
            spec("flow"),
            spec("parallel"),
            spec("nested-group-unchecked"),
            spec("ordered-helper-review"),
            spec("branch-group"),
            spec("multitab"),
          ],
        },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-assert-after-navigation.snap");
});

it("snapshots navigation across static and unresolved flow boundaries", async () => {
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        { invalid: [spec("coverage-boundaries")] },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-navigation-coverage-boundaries.snap");
});

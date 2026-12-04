// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

const rule = "playwright-require-interaction";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

function spec(name, options) {
  const path = `${rule}/${name}.spec.ts`;
  return {
    code: fixture(path),
    filename: resolve(fixtureRoot, path),
    ...(options === undefined ? {} : { options }),
  };
}

const audit = [{ allowTags: ["@audit"] }];
const none = [{ allowTags: [] }];

it("snapshots navigation tests that must perform a user action", async () => {
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        {
          valid: [
            spec("direct-action"),
            spec("helper-action"),
            spec("tag-on-test"),
            spec("tag-on-describe"),
            spec("custom-tag", audit),
            spec("keyboard-mouse"),
            spec("tag-const"),
            spec("step-action"),
            spec("extended-step"),
            spec("no-navigation"),
            spec("imported"),
            spec("suppressed"),
            spec("before-each-click"),
            spec("before-all-click"),
          ],
          invalid: [
            spec("navigation-only"),
            spec("hover"),
            spec("set-checked"),
            spec("tag-near-miss"),
            spec("tag-unresolved"),
            spec("uninvoked-callback"),
            spec("custom-tag"),
            spec("before-each"),
            spec("after-hooks"),
            spec("before-all"),
            spec("tag-on-test", none),
            spec("tag-on-test", audit),
            spec("imported-unrelated"),
            spec("expect-alias"),
            spec("extended-test"),
            spec("touchscreen"),
            spec("trial"),
            spec("require-binding"),
          ],
        },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-require-interaction.snap");
});

// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

const rule = "playwright-require-interaction";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

function spec(name, options, directory = rule) {
  const path = `${directory}/${name}.spec.ts`;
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
            spec("plain-action"),
            spec("setup-registration"),
            spec("unknown-setup-guard"),
            spec("passing-setup-guard"),
            spec("skipped-describe"),
            spec("frame-owner"),
            spec("iframe", undefined, "playwright-assert-after-navigation"),
            spec("tag-on-test"),
            spec("tag-on-describe"),
            spec("named-suite-smoke"),
            spec("unreachable-suite"),
            spec("fixture-registrar"),
            spec("suppressed"),
          ],
          invalid: [
            spec("navigation-only"),
            spec("mixed-frame-action", undefined, "playwright-assert-after-navigation"),
            spec("uncertain-frames", undefined, "playwright-assert-after-navigation"),
            spec("screenshot", undefined, "playwright-assert-after-navigation"),
            spec("optional-page-navigation", undefined, "playwright-assert-after-navigation"),
            spec("wrapped-suite"),
            spec("frame-owner-no-action"),
            spec("setup-action"),
            spec("unreachable-setup"),
            spec("named-suite-smoke", none),
            spec("concise-suite"),
            spec("reused-suite-callback"),
            spec("wait-for-url", undefined, "playwright-assert-after-navigation"),
            spec("hover"),
            spec("tag-near-miss"),
            spec("tag-on-test", none),
            spec("tag-on-test", audit),
          ],
        },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-require-interaction.snap");
});

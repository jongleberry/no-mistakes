// no-mistakes-disable-file test-correspondence -- exercises the rules through the plugin registry
import { expect, it } from "vitest";
import { configuredFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture, getLinter, require } from "./helpers.mjs";

it("preserves receiver and assertion scope across Playwright rules", async () => {
  const file = "playwright-locator-catalog.spec.ts";
  const findings = configuredFindings(
    fixture(file),
    {
      "no-mistakes/playwright-no-voided-locator": "error",
      "no-mistakes/playwright-assert-after-navigation": "error",
      "no-mistakes/playwright-assertion-timeout-cap": "error",
      "no-mistakes/playwright-require-interaction": "error",
    },
    `playwright/${file}`,
  );
  await expect(snapshotDocument({ findings })).toMatchFileSnapshot(
    "snapshots/playwright-locator-catalog.snap",
  );
});

const { fixtureBindings, valueOf } = require("../src/rules/playwright-navigation-bindings");

it("tracks the originating page through locator chains and rejects non-locators", () => {
  let results;
  const probe = {
    create(context) {
      return {
        ArrowFunctionExpression(callback) {
          const bindings = fixtureBindings(callback, context);
          const returned = callback.body.body.at(-1).argument;
          results = valueOf(returned, context, bindings).fixtures;
        },
      };
    },
  };
  const errors = getLinter().verify(fixture("playwright-locator-bindings.js"), {
    plugins: { probe: { rules: { origins: probe } } },
    rules: { "probe/origins": "error" },
  });
  expect(errors).toEqual([]);
  expect(results.get("primary").kind).toBe("locator");
  expect(results.get("primary").page.type).toBe("ArrowFunctionExpression");
  expect(results.get("secondary").kind).toBe("locator");
  expect(results.get("secondary").page.name).toBe("other");
  expect(results.get("invalid")).toBeNull();
  expect(results.get("action")).toBeNull();
});

// no-mistakes-disable-file test-correspondence -- exercises the rules through the plugin registry
import { expect, it } from "vitest";
import { configuredFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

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

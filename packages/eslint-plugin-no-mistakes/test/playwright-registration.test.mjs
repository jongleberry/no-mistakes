import { expect, it } from "vitest";
import { pluginFindings } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

it("recognizes only configured fixture imports and their extensions", async () => {
  const file = "playwright-registration/shared.spec.ts";
  const code = fixture(file);
  const options = { registrationPackages: ["./fixture", "@suite/fixture"] };
  const results = {};
  for (const [rule, lines] of Object.entries({
    "playwright-assert-after-navigation": [8, 12, 25],
    "playwright-require-interaction": [7, 11, 24],
    "playwright-no-voided-locator": [29, 35],
  })) {
    expect(pluginFindings(code, rule, undefined, file)).toEqual([]);
    results[rule] = pluginFindings(code, rule, options, file);
    expect(
      results[rule].map((finding) => finding.line),
      rule,
    ).toEqual(lines);
  }
  await expect(JSON.stringify(results, null, 2)).toMatchFileSnapshot(
    "snapshots/playwright-registration.snap",
  );
});

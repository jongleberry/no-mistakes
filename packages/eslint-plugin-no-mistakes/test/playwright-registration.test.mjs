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

const registrationRules = [
  "assert-after-navigation",
  "require-interaction",
  "no-voided-locator",
  "no-meta-chord",
];

it("tracks fixture assertions without widening default imports", async () => {
  const results = {};
  for (const name of [
    "both",
    "renamed",
    "namespace",
    "commonjs",
    "only-test",
    "only-expect",
    "soft",
    "poll",
    "poll-unknown",
    "sdk-soft",
    "other",
    "unknown",
  ]) {
    const file = `playwright-registration/${name}.spec.ts`;
    const code = fixture(file);
    const options = {
      registrationPackages:
        name === "only-expect" ? ["./fixture", "@playwright/test"] : ["./fixture"],
    };
    for (const suffix of registrationRules) {
      const rule = `playwright-${suffix}`;
      expect(pluginFindings(code, rule, undefined, file)).toEqual([]);
      const findings = pluginFindings(code, rule, options, file);
      results[`${name}/${suffix}`] = findings;
    }
  }
  await expect(JSON.stringify(results, null, 2)).toMatchFileSnapshot(
    "snapshots/playwright-fixture-expect.snap",
  );
});

it("leaves local callees without initializers alone with or without fixture packages", () => {
  const file = "playwright-registration/declarations.spec.ts";
  const code = fixture(file);
  for (const suffix of registrationRules) {
    const rule = `playwright-${suffix}`;
    const baseline = pluginFindings(code, rule, undefined, file);
    expect(baseline, rule).toEqual([]);
    expect(pluginFindings(code, rule, { registrationPackages: ["./fixture"] }, file), rule).toEqual(
      baseline,
    );
  }
});

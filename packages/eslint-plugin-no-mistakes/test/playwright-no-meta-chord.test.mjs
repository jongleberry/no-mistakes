import { resolve } from "node:path";
import { expect, it } from "vitest";
import { configuredFindings, oxlintFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, plugin, runOxlintAsync } from "./helpers.mjs";

const directory = "portable-assertions";
const root = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", directory);
const { rules } = JSON.parse(fixture(directory + "/.oxlintrc.json"));

it("keeps portability and async matcher checks opt-in", () => {
  for (const name of Object.keys(rules)) {
    expect(plugin.configs.recommended.rules).not.toHaveProperty(name);
    expect(plugin.configs.strict.rules).not.toHaveProperty(name);
  }
});

it("checks Playwright shortcuts and async assertions in both engines", async () => {
  const files = [
    "parameters.test.mts",
    "declare-function.spec.ts",
    "custom.spec.ts",
    "extensions.spec.ts",
    "shortcuts.spec.ts",
    "conditional-pages.spec.ts",
    "rejections.test.ts",
    "suppressed.spec.ts",
  ];
  const eslint = files.flatMap((file) =>
    configuredFindings(fixture(directory + "/" + file), rules, resolve(root, file)),
  );
  const result = await runOxlintAsync({
    config: resolve(root, ".oxlintrc.json"),
    files: files.map((file) => resolve(root, file)),
    timeout: 10000,
  });
  expect(result.status, result.stderr).toBe(1);
  const oxlint = oxlintFindings(result.diagnostics);
  await expect(snapshotDocument({ eslint, oxlint })).toMatchFileSnapshot(
    "snapshots/portable-assertions.snap",
  );
});

it("defaults to Playwright and locally known async operations", async () => {
  const defaults = Object.fromEntries(Object.keys(rules).map((key) => [key, "error"]));
  const findings = [
    "custom.spec.ts",
    "shortcuts.spec.ts",
    "conditional-pages.spec.ts",
    "rejections.test.ts",
  ].flatMap((file) =>
    configuredFindings(fixture(directory + "/" + file), defaults, resolve(root, file)),
  );
  await expect(snapshotDocument(findings)).toMatchFileSnapshot(
    "snapshots/portable-assertions-defaults.snap",
  );
});

it("tracks conditional locator chains and distinguishes XPath frame indices", async () => {
  const root = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");
  const rules = {
    "no-mistakes/playwright-no-meta-chord": "error",
    "no-mistakes/playwright-assert-after-navigation": "error",
  };
  const eslint = [
    "portable-assertions/conditional-locators.spec.ts",
    "playwright-assert-after-navigation/parenthesized-xpath.spec.ts",
  ].flatMap((file) => configuredFindings(fixture(file), rules, resolve(root, file)));
  await expect(snapshotDocument({ eslint })).toMatchFileSnapshot(
    "snapshots/conditional-locators.snap",
  );
});

it("proves local receiver types for shortcuts and discarded locators", async () => {
  const files = ["local-receivers.spec.mts", "receiver-boundaries.spec.mts"];
  const eslint = files.flatMap((file) =>
    configuredFindings(
      fixture(directory + "/" + file),
      {
        "no-mistakes/playwright-no-meta-chord": "error",
        "no-mistakes/playwright-no-voided-locator": "error",
      },
      resolve(root, file),
    ),
  );
  const result = await runOxlintAsync({
    config: resolve(root, ".oxlintrc.json"),
    files: files.map((file) => resolve(root, file)),
    timeout: 10000,
  });
  expect(result.status, result.stderr).toBe(1);
  const oxlint = oxlintFindings(result.diagnostics);
  expect(oxlint.map((item) => item.line)).toEqual([9, 11, 12, 16, 17, 19, 25, 40, 41, 42]);
  expect(eslint.map((item) => item.line)).toEqual([9, 11, 12, 14, 16, 17, 19, 25, 40, 41, 42]);
  await expect(snapshotDocument({ eslint, oxlint })).toMatchFileSnapshot(
    "snapshots/local-receivers.snap",
  );
});

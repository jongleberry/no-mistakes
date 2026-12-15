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

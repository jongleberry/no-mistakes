// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import {
  oxlintFindings,
  pluginFindings,
  snapshotDocument,
  snapshotSuite,
} from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, plugin } from "./helpers.mjs";

const rule = "playwright-no-absence-only-assertions";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

function spec(name, options) {
  const path = `${rule}/${name}`;
  const entry = { code: fixture(path), filename: resolve(fixtureRoot, path) };
  if (options !== undefined) entry.options = [options];
  return entry;
}

it("is opt-in and non-fixable", () => {
  expect(plugin.rules[rule].meta.docs.recommended).toBe(false);
  expect(plugin.rules[rule].meta.fixable).toBeUndefined();
});

it("snapshots absence-only Playwright assertion findings", async () => {
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        {
          valid: [
            spec("positive-assertions.spec.ts"),
            spec("declare-function-valid.spec.ts"),
            spec("non-playwright.spec.ts"),
            spec("suppressed.spec.ts"),
            spec("suppressed-file.spec.ts"),
            spec("before-each-top-level.spec.ts"),
            spec("before-each-describe.spec.ts"),
            spec("positive-helper-option.spec.ts", {
              positiveAssertionHelpers: ["assertMenuOpen"],
            }),
            spec("custom-fixtures.spec.ts"),
          ],
          invalid: [
            spec("absence-only.spec.ts"),
            spec("declare-function-invalid.spec.ts"),
            spec("unrelated-value-assertions.spec.ts"),
            spec("before-each-absence-only.spec.ts"),
            spec("before-each-top-level-absence-only.spec.ts"),
            spec("before-each-sibling.spec.ts"),
            spec("cjs-absence-only.spec.js"),
            spec("custom-fixtures.spec.ts", { registrationPackages: ["./fixtures"] }),
            spec("positive-helper-option.spec.ts"),
          ],
        },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-no-absence-only-assertions.snap");
});

it("matches Oxlint findings on the saved absence-only fixture", () => {
  const repo = resolve(__dirname, "../../..");
  const fixturePath = `${rule}/absence-only.spec.ts`;
  const configPath = resolve(fixtureRoot, `${rule}/.oxlintrc.json`);
  const result = spawnSync(
    process.execPath,
    [
      resolve(repo, "node_modules/oxlint/bin/oxlint"),
      "--config",
      configPath,
      "--format",
      "json",
      "--no-ignore",
      resolve(fixtureRoot, fixturePath),
    ],
    { cwd: repo, encoding: "utf8", timeout: 15_000 },
  );
  expect(result.error, result.stderr).toBeUndefined();
  expect(result.status, result.stdout + result.stderr).toBe(1);
  const oxlint = oxlintFindings(JSON.parse(result.stdout).diagnostics);
  const eslint = pluginFindings(fixture(fixturePath), rule, undefined, fixturePath);
  expect(oxlint.map(({ line, message }) => [line, message])).toEqual(
    eslint.map(({ line, message }) => [line, message]),
  );
});

it("skips body-less declarations under Oxlint", () => {
  const repo = resolve(__dirname, "../../..");
  const fixturePath = resolve(fixtureRoot, rule, "declare-function-valid.spec.ts");
  const result = spawnSync(
    process.execPath,
    [
      resolve(repo, "node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(fixtureRoot, rule, ".oxlintrc.json"),
      "--format",
      "json",
      "--no-ignore",
      fixturePath,
    ],
    { cwd: repo, encoding: "utf8", timeout: 15_000 },
  );
  expect(result.error, result.stderr).toBeUndefined();
  expect(result.status, result.stdout + result.stderr).toBe(0);
  expect(JSON.parse(result.stdout).diagnostics).toEqual([]);
});

it("reports absence-only assertions after skipping body-less declarations under Oxlint", () => {
  const repo = resolve(__dirname, "../../..");
  const fixturePath = `${rule}/declare-function-invalid.spec.ts`;
  const result = spawnSync(
    process.execPath,
    [
      resolve(repo, "node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(fixtureRoot, rule, ".oxlintrc.json"),
      "--format",
      "json",
      "--no-ignore",
      resolve(fixtureRoot, fixturePath),
    ],
    { cwd: repo, encoding: "utf8", timeout: 15_000 },
  );
  expect(result.error, result.stderr).toBeUndefined();
  expect(result.status, result.stdout + result.stderr).toBe(1);
  const oxlint = oxlintFindings(JSON.parse(result.stdout).diagnostics);
  const eslint = pluginFindings(fixture(fixturePath), rule, undefined, fixturePath);
  expect(oxlint.map(({ line, message }) => [line, message])).toEqual(
    eslint.map(({ line, message }) => [line, message]),
  );
});

it("recognizes computed keys, unreassigned let aliases, and optional expect modifiers", () => {
  const validPath = `${rule}/computed-alias-optional-valid.spec.ts`;
  const invalidPath = `${rule}/computed-alias-optional-invalid.spec.ts`;
  expect(pluginFindings(fixture(validPath), rule, undefined, validPath)).toEqual([]);
  const messages = pluginFindings(fixture(invalidPath), rule, undefined, invalidPath);
  expect(messages).toHaveLength(1);
});

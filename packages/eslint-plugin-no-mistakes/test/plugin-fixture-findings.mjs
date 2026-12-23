import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { __dirname, lint, runOxlint } from "./helpers.mjs";

export function fixtureRoot(rule) {
  return resolve(__dirname, "../../../test-cases/eslint-plugin", rule, "fixture");
}

// One Oxlint config drives both linters, so their options cannot drift apart.
export function eslintFixture(rule, config, file) {
  const root = fixtureRoot(rule);
  const { rules } = JSON.parse(readFileSync(resolve(root, config), "utf8"));
  return lint(readFileSync(resolve(root, file), "utf8"), rules, resolve(root, file)).map(
    ({ line, message }) => ({ line, message }),
  );
}

export function oxlintFixture(rule, config, file) {
  const root = fixtureRoot(rule);
  const result = runOxlint({ config: resolve(root, config), files: [resolve(root, file)] });
  if (result.error) throw result.error;
  return result.diagnostics
    .map((item) => ({ line: item.labels[0].span.line, message: item.message }))
    .sort((left, right) => left.line - right.line);
}

export function bothFindings(rule, cases) {
  return cases.map(([config, file]) => {
    const eslint = eslintFixture(rule, config, file);
    const oxlint = oxlintFixture(rule, config, file);
    return { config, file, eslint, oxlint };
  });
}

export function formatFindings(rows) {
  const lines = (findings) => findings.map((item) => `  ${item.line}: ${item.message}`);
  return rows
    .map(({ config, file, eslint, oxlint }) =>
      [`# ${config} ${file}`, "eslint", ...lines(eslint), "oxlint", ...lines(oxlint)].join("\n"),
    )
    .join("\n\n")
    .concat("\n");
}

// `valid` files must be clean in both linters. `invalid` output is snapshotted,
// and both linters must report the same lines. A rule with a second suite names it.
export function describeOptInForms(rule, suite, name = rule) {
  describe(`${name} opt-in forms`, () => {
    it("reports the same invalid forms in ESLint and Oxlint", { timeout: 60_000 }, async () => {
      const rows = bothFindings(rule, suite.invalid);
      for (const { config, file, eslint, oxlint } of rows) {
        const lines = (findings) => findings.map((item) => item.line);
        assert.ok(eslint.length > 0, `${config} ${file}`);
        assert.deepEqual(lines(oxlint), lines(eslint), `${config} ${file}`);
      }
      await expect(formatFindings(rows)).toMatchFileSnapshot(`./snapshots/${name}-opt-in.snap`);
    });

    it("stays quiet on the valid forms", { timeout: 60_000 }, () => {
      for (const [config, file] of suite.valid) {
        assert.deepEqual(eslintFixture(rule, config, file), [], `${config} ${file}`);
        assert.deepEqual(oxlintFixture(rule, config, file), [], `${config} ${file}`);
      }
    });

    it.each(suite.rejected)("rejects the options in %s", { timeout: 60_000 }, (config) => {
      const [, file] = suite.invalid[0];
      assert.throws(() => eslintFixture(rule, config, file), /pattern|oneOf|must|schema|should/i);
      assert.throws(() => oxlintFixture(rule, config, file));
    });
  });
}

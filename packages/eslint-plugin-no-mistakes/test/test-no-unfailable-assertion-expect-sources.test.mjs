// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry and Oxlint
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import {
  languageOptionsFindings,
  oxlintFindings,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, oxlintBin } from "./helpers.mjs";

const rule = "test-no-unfailable-assertion";
const dir = resolve(
  __dirname,
  "../../..",
  "test-cases/eslint-snippets/fixture",
  rule,
  "expect-sources",
);
const options = { expectSources: ["../../helpers/check.mts"] };

function run(name, config) {
  const filename = resolve(dir, name);
  return languageOptionsFindings({
    code: fixture(`${rule}/expect-sources/${name}`),
    rule,
    options: config === undefined ? undefined : [config],
    filename,
    languageOptions: { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
  }).map(({ line }) => line);
}

it("trusts only configured expect sources and detects stable indexed reads", async () => {
  const rows = [
    ["invalid.test.ts", undefined, []],
    ["invalid.test.ts", options, [6, 7, 8]],
    ["valid.test.ts", options, []],
    ["repeated.test.ts", undefined, [2, 3]],
    ["indexed.test.ts", undefined, [15, 16, 17, 18, 19]],
  ].map(([name, config, lines]) => {
    expect(run(name, config), `${name} ${JSON.stringify(config)}`).toEqual(lines);
    return { file: name, options: config ?? null, lines };
  });
  await expect(snapshotDocument(rows)).toMatchFileSnapshot(`snapshots/${rule}-expect-sources.snap`);
});

it("reports the same trusted-source and repeated read findings through Oxlint", () => {
  const result = spawnSync(
    process.execPath,
    [
      oxlintBin,
      "--format",
      "json",
      "--no-ignore",
      "invalid.test.ts",
      "valid.test.ts",
      "repeated.test.ts",
    ],
    { cwd: dir, encoding: "utf8", timeout: 15_000 },
  );
  expect(result.error, result.stderr).toBeUndefined();
  const lines = oxlintFindings(JSON.parse(result.stdout).diagnostics).map(
    ({ file, line }) => `${file.split("/").pop()}:${line}`,
  );
  expect(lines).toEqual([
    "invalid.test.ts:6",
    "invalid.test.ts:7",
    "invalid.test.ts:8",
    "repeated.test.ts:2",
    "repeated.test.ts:3",
  ]);
});

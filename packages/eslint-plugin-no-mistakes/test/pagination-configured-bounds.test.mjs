// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry and Oxlint
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { oxlintFindings, pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

const root = resolve(__dirname, "../../..");
const rule = "pagination-no-exact-limit-has-next";
const configured = {
  bounds: ["pageSize", "options.limit", "pageLimit"],
  rowProperties: ["rows"],
  literalFetchSizes: true,
};
const helpers = {
  names: ["hasMore", "hasNextPage"],
  bounds: ["limit", "getEffectiveLimit()"],
  literalFetchSizes: true,
  checkUnverifiedLengths: true,
};
const cases = [
  ["bounds-invalid.mjs", undefined],
  ["bounds-invalid.mjs", configured],
  ["bounds-valid.mjs", configured],
  ["helper-invalid.mjs", helpers],
  ["helper-valid.mjs", helpers],
  ["helper-invalid.mjs", { ...helpers, checkUnverifiedLengths: false }],
  ["helper-invalid.mjs", { ...helpers, literalFetchSizes: false, bounds: ["limit"] }],
];

it("snapshots configured page bounds", async () => {
  const rows = cases.map(([name, options]) => {
    const file = `test-cases/eslint-snippets/fixture/${rule}/${name}`;
    return {
      file,
      options: options ?? null,
      findings: pluginFindings(fixture(`${rule}/${name}`), rule, options, file),
    };
  });
  expect(rows[0].findings).toEqual([]);
  expect(rows[1].findings).toHaveLength(11);
  expect(rows[2].findings).toEqual([]);
  expect(rows.slice(3).map(({ findings }) => findings.length)).toEqual([2, 0, 0, 0]);
  await expect(snapshotDocument(rows)).toMatchFileSnapshot(`snapshots/${rule}-bounds.snap`);
});

it("reports the same configured bounds through Oxlint", () => {
  const configPath = "oxlint-pagination-bounds.json";
  const { overrides } = JSON.parse(readFileSync(resolve(root, "test-cases", configPath), "utf8"));
  const result = spawnSync(
    process.execPath,
    [
      resolve(root, "node_modules/oxlint/bin/oxlint"),
      "--config",
      configPath,
      "--format",
      "json",
      "--no-ignore",
      ...overrides.flatMap(({ files }) => files),
    ],
    { cwd: resolve(root, "test-cases"), encoding: "utf8", timeout: 15_000 },
  );
  expect(result.error, result.stderr).toBeUndefined();
  const lines = oxlintFindings(JSON.parse(result.stdout).diagnostics).map(
    ({ file, line }) => `${file.split("/").pop()}:${line}`,
  );
  expect(lines.sort()).toEqual(
    [
      ...[3, 7, 11, 15, 19, 24, 29, 34, 39, 44, 49].map((line) => `bounds-invalid.mjs:${line}`),
      "helper-invalid.mjs:3",
      "helper-invalid.mjs:4",
    ].sort(),
  );
});

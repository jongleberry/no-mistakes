import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import parser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { __dirname, fixture, plugin } from "./helpers.mjs";
import {
  oxlintFindings,
  pluginFindings,
  snapshotCases,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";

const require = createRequire(import.meta.url);
const pathIdentity = require("../src/rules/test-no-config-mirror-path-identity.js");
const { createPathResolver } = require("../src/rules/test-no-config-mirror-paths.js");

const rule = "test-no-config-mirror-assertion";
const root = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", rule);
const defaultFiles = [
  "sources.test.ts",
  "sources-cjs.spec.cjs",
  "statements-and-import-equals.test.ts",
  "edge-cases.test.ts",
  "anonymous-default.test.ts",
  "dynamic-require.test.ts",
  "sinks.test.ts",
  "parsed.test.ts",
  "custom-parser.test.ts",
  "cross-file.test.ts",
  "mixed-module.test.ts",
  "executed.test.ts",
  "exec-shell-options.test.ts",
  "shell-file-url.test.ts",
  "write-flow.test.ts",
  "writable-global.test.ts",
  "path-binding.test.ts",
  "fixtures-and-written.test.ts",
  "custom-fixture-dirs.test.ts",
  "suppressions.test.ts",
  "suppressed-file.test.ts",
  "suppressed-file-no-reason.test.ts",
  "exemptions.test.ts",
  "exemptions-global-vi.test.ts",
  "shadowed.test.ts",
  "fs-extra-and-replacement.test.ts",
  "helper.ts",
];

it("snapshots config-mirror assertion diagnostics in ESLint and Oxlint", async () => {
  const eslintDefault = defaultFiles.map((file) => {
    const sourceType = file.endsWith(".cjs") ? "commonjs" : "module";
    return {
      name: file,
      file,
      rule,
      findings: pluginFindings(fixture(`${rule}/${file}`), rule, undefined, file, {}, sourceType),
      ...(sourceType === "commonjs" ? { sourceType } : {}),
    };
  });
  const optionCases = [
    {
      name: "custom-parser.test.ts (configured parsers)",
      file: "custom-parser.test.ts",
      rule,
      options: {
        parsers: [
          { module: "smol-toml", name: "parse" },
          { module: "custom-ini", name: "default" },
        ],
      },
      findings: pluginFindings(
        fixture(`${rule}/custom-parser.test.ts`),
        rule,
        {
          parsers: [
            { module: "smol-toml", name: "parse" },
            { module: "custom-ini", name: "default" },
          ],
        },
        "custom-parser.test.ts",
      ),
    },
    {
      name: "custom-fixture-dirs.test.ts (testdata)",
      file: "custom-fixture-dirs.test.ts",
      rule,
      options: { fixtureDirs: ["testdata"] },
      findings: pluginFindings(
        fixture(`${rule}/custom-fixture-dirs.test.ts`),
        rule,
        { fixtureDirs: ["testdata"] },
        "custom-fixture-dirs.test.ts",
      ),
    },
  ];

  const result = spawnSync(
    process.execPath,
    [
      resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(root, ".oxlintrc.json"),
      "--format",
      "json",
      ...defaultFiles.map((file) => resolve(root, file)),
    ],
    { encoding: "utf8" },
  );
  expect(result.stderr).toBe("");
  expect(result.status).toBe(1);
  const oxlint = oxlintFindings(JSON.parse(result.stdout).diagnostics);
  expect(oxlint.map(({ file, line }) => [file.split("/").at(-1), line]).sort()).toEqual(
    eslintDefault.flatMap(({ file, findings }) => findings.map(({ line }) => [file, line])).sort(),
  );
  await expect(
    snapshotDocument({ eslint: snapshotCases([...eslintDefault, ...optionCases]), oxlint }),
  ).toMatchFileSnapshot("snapshots/test-no-config-mirror-assertion.snap");
});

it.each([
  {
    file: "path-identity.test.ts",
    lines: [14, 19, 26, 38, 54, 77, 86, 99, 106, 129, 136],
    snapshot: "path-identity",
  },
  { file: "runtime-cwd.test.ts", lines: [8, 22], snapshot: "runtime-cwd" },
  { file: "imported-cwd.test.ts", lines: [8], snapshot: "imported-cwd" },
])("tracks file identity in $file", async ({ file, lines, snapshot }) => {
  const eslint = pluginFindings(fixture(`${rule}/${file}`), rule, { fixtureDirs: [] }, file);
  const result = spawnSync(
    process.execPath,
    [
      resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(root, "path-identity.oxlintrc.json"),
      "--format",
      "json",
      file,
    ],
    { cwd: root, encoding: "utf8" },
  );
  expect(result.stderr).toBe("");
  expect(result.status).toBe(1);
  const oxlint = oxlintFindings(JSON.parse(result.stdout).diagnostics);
  expect(eslint.map(({ line }) => line)).toEqual(lines);
  expect(oxlint.map(({ line }) => line)).toEqual(lines);
  await expect(snapshotDocument({ eslint, oxlint })).toMatchFileSnapshot(
    `snapshots/test-no-config-mirror-${snapshot}.snap`,
  );
});

it("uses the path style of the analyzed path when building identity keys", () => {
  const paths = JSON.parse(fixture(`${rule}/path-separators.json`));
  for (const { cwd, literal, key, hasDirectory } of paths) {
    const result = pathIdentity.normalizePathResult("cwd", [literal], new Set(), { cwd });
    expect(result.key).toBe(key);
    expect(pathIdentity.hasDirectorySeparator(literal, cwd)).toBe(hasDirectory);
  }
});

it("retains the effective drive for a rooted Windows resolve operand", () => {
  const cases = JSON.parse(fixture(`${rule}/resolve-operands.json`));
  for (const { args, cwd, suffix } of cases) {
    expect(pathIdentity.pathOperands(args, true, (value) => value, { cwd }).operands).toEqual(
      suffix,
    );
  }
});

it("keeps rooted Windows paths distinct from UNC paths and parent drives", () => {
  const { cwd, join, joinedKey, cases } = JSON.parse(
    fixture(`${rule}/windows-execution-paths.json`),
  );
  expect(pathIdentity.normalizePathResult("cwd", join, new Set(), { cwd }).key).toBe(joinedKey);
  const context = { cwd, filename: "case.test.ts" };
  const { resolveExecutedPath } = createPathResolver(context, () => null, new Set());
  for (const { script, childCwd, key } of cases) {
    expect(resolveExecutedPath(script, childCwd)?.key ?? null).toBe(key);
  }
});

it("joins a nested rooted operand without adding the Windows drive", () => {
  const source = fixture(`${rule}/windows-nested-join.js`);
  const expression = parser.parse(source).body[0].expression;
  const context = { cwd: "C:/repo", filename: "case.test.ts" };
  const { resolvePath } = createPathResolver(context, (callee) => `path.${callee.name}`, new Set());
  expect(resolvePath(expression).key).toBe("C:/repo/copy/config.json");
});

it("keeps inferred Windows roots dependent on the working directory", () => {
  const source = fixture(`${rule}/windows-resolve-root.js`);
  const { body } = parser.parse(source);
  const context = { cwd: "C:/repo", filename: "case.test.ts" };
  const { resolvePath } = createPathResolver(context, () => "path.resolve", new Set());
  const paths = body.map(({ expression }) => resolvePath(expression));
  expect(paths.map(({ key, fixedRoot }) => [key, fixedRoot])).toEqual([
    ["C:/repo/config.json", false],
    ["C:/config.json", false],
    ["C:/config.json", true],
  ]);
});

it("preserves file URL destinations on a different Windows share", () => {
  const cases = JSON.parse(fixture(`${rule}/file-url-shares.json`));
  for (const { filename, url, directory, key } of cases) {
    const operand = pathIdentity.relativeFileUrl(url, filename);
    expect(
      pathIdentity.normalizePathResult("fileDir", [operand], new Set(), { fileDir: directory }).key,
    ).toBe(key);
  }
});

it("exports the rule for opt-in use", () => {
  expect(plugin.rules[rule]).toBeDefined();
  expect(plugin.configs.recommended.rules[`no-mistakes/${rule}`]).toBeUndefined();
  expect(plugin.configs.strict.rules[`no-mistakes/${rule}`]).toBeUndefined();
});

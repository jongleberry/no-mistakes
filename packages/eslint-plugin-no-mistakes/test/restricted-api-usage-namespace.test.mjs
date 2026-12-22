import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { builtinModules } from "node:module";
import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { describe, expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { fixture, __dirname, lint, require } from "./helpers.mjs";

const { NAME_SLOTS } = require("../src/rules/restricted-api-usage-positions.js");
const {
  BARE_NODE_BUILTINS,
  sourcesMatch,
} = require("../src/rules/restricted-api-usage-sources.js");

const id = "restricted-api-usage";
const root = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", id);
const oxlintBin = resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint");
const languageOptions = {
  ecmaVersion: 2024,
  sourceType: "module",
  globals: {},
  parserOptions: { ecmaFeatures: { jsx: true } },
};

const runnerTarget = {
  source: "@example/test-runner",
  importedNamePattern: "^(test|mergeTests|default)$",
};
const sdkTarget = {
  source: "@example/sdk",
  importedNamePattern: "^(paginate[A-Z].*|default)$",
};
const bareChildProcessTarget = {
  source: "child_process",
  importedNamePattern: "^(execSync|execFile|spawn|fork|ChildProcess)$",
};
const nodeFsPromisesTarget = {
  source: "node:fs/promises",
  importedNamePattern: "^(readFile|writeFile)$",
};
const nodeTestOnlyTarget = {
  source: "node:test",
  importedNamePattern: "^test$",
};
const nodeProcessTarget = {
  source: "node:process",
  importedNamePattern: "^default$",
};
const nodePunycodeTarget = {
  source: "node:punycode",
  importedNamePattern: "^default$",
};
const sequenceTargets = [
  sdkTarget,
  { callNamePattern: "^setInterval$" },
  { callNamePattern: "^goto$", discardedResultOnly: true },
  { constructNamePattern: "^RateLimitedWorker$" },
  { referenceNamePattern: "^blockingWait$" },
];
const combinedTargets = [
  runnerTarget,
  sdkTarget,
  bareChildProcessTarget,
  nodeFsPromisesTarget,
  nodeTestOnlyTarget,
  nodeProcessTarget,
  nodePunycodeTarget,
  ...sequenceTargets.slice(1),
];

function snapshotCase(name, options) {
  return {
    code: fixture(`${id}/${name}`),
    filename: resolve(root, name),
    options: [options],
    languageOptions: { parser: tsParser },
  };
}

function checkFile(name, options) {
  return lint(
    fixture(`${id}/${name}`),
    { [`no-mistakes/${id}`]: ["error", options] },
    resolve(root, name),
  );
}

function assertOxlintParity(files, configName, options) {
  const result = spawnSync(
    process.execPath,
    [
      oxlintBin,
      "--config",
      resolve(root, configName),
      "--format",
      "json",
      "--no-ignore",
      ...files.map((name) => resolve(root, name)),
    ],
    { encoding: "utf8" },
  );
  assert.equal(result.error, undefined, result.stderr);
  const diagnostics = JSON.parse(result.stdout).diagnostics.filter((item) =>
    item.code?.includes(id),
  );
  const byLineAndMessage = (left, right) => left[0] - right[0] || left[1].localeCompare(right[1]);
  for (const name of files) {
    const expected = checkFile(name, options)
      .map((item) => [item.line, item.message])
      .sort(byLineAndMessage);
    const actual = diagnostics
      .filter((item) => item.filename.endsWith(`/${name}`))
      .map((item) => [item.labels[0].span.line, item.message])
      .sort(byLineAndMessage);
    assert.deepEqual(actual, expected, `ESLint and Oxlint must agree on ${name} (${configName})`);
  }
}

describe(`${id} namespace, sequence, node: builtin, and includeTypeImports forms`, () => {
  it("snapshots clean twins and reported forms with includeTypeImports off and on", async () => {
    await expect(
      snapshotDocument({
        [id]: snapshotSuite(id, languageOptions, {
          valid: [
            snapshotCase("import-forms-pass.ts", { targets: combinedTargets }),
            snapshotCase("type-imports-clean.ts", {
              includeTypeImports: true,
              targets: [
                runnerTarget,
                sdkTarget,
                bareChildProcessTarget,
                { source: "test", importedNamePattern: "^(test|TestContext)$" },
              ],
            }),
          ],
          invalid: [
            snapshotCase("namespace-forms.ts", { targets: [runnerTarget] }),
            snapshotCase("sequence-callees.ts", { targets: sequenceTargets }),
            snapshotCase("node-builtins-and-types.ts", {
              targets: [
                runnerTarget,
                sdkTarget,
                bareChildProcessTarget,
                nodeFsPromisesTarget,
                nodeTestOnlyTarget,
              ],
            }),
            snapshotCase("node-builtins-and-types.ts", {
              includeTypeImports: true,
              targets: [
                runnerTarget,
                sdkTarget,
                bareChildProcessTarget,
                nodeFsPromisesTarget,
                nodeTestOnlyTarget,
              ],
            }),
          ],
        }),
      }),
    ).toMatchFileSnapshot("snapshots/restricted-api-usage-namespace.snap");
  });

  it("never treats an npm package as a node: builtin alias in either direction", () => {
    const withNpmTestTarget = checkFile("node-builtins-and-types.ts", {
      targets: [{ source: "test", importedNamePattern: "^test$" }],
    });
    assert.deepEqual(
      withNpmTestTarget.map((finding) => finding.line),
      [6],
    );

    const withNodeOnlyTarget = checkFile("node-builtins-and-types.ts", {
      targets: [nodeTestOnlyTarget],
    });
    assert.deepEqual(
      withNodeOnlyTarget.map((finding) => finding.line),
      [5],
    );
    assert.equal(sourcesMatch("node:fs/", "fs/"), false);
    assert.equal(sourcesMatch("node:fs//promises", "fs//promises"), false);
    assert.equal(sourcesMatch("node:process", "process/browser"), false);
    assert.equal(sourcesMatch("node:punycode", "punycode/"), false);
    assert.equal(sourcesMatch("node:test/reporters", "test/reporters"), false);
    assert.equal(sourcesMatch("node:_stream_readable", "_stream_readable"), true);
    assert.equal(sourcesMatch("node:util/types", "util/types"), true);
    assert.equal(sourcesMatch(undefined, "fs"), false);
  });

  it("matches exact bare Node built-ins and subpaths against node:module builtinModules", () => {
    const rustSource = readFileSync(
      resolve(
        __dirname,
        "../../../crates/no-mistakes-ts-analysis/src/ts_resolver/node_builtins.rs",
      ),
      "utf8",
    );
    const extractArray = (constName) => {
      const block = rustSource.match(
        new RegExp(`const ${constName}: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`),
      );
      assert.ok(block, `missing ${constName} in node_builtins.rs`);
      return [...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
    };
    const rustBareBuiltins = [
      ...extractArray("NODE_BUILTIN_MODULES"),
      ...extractArray("NODE_BUILTIN_SUBPATHS"),
    ].sort();
    const jsBareBuiltins = [...BARE_NODE_BUILTINS].sort();
    assert.equal(rustBareBuiltins.length, new Set(rustBareBuiltins).size);
    assert.deepEqual(jsBareBuiltins, rustBareBuiltins);

    const missingRuntimeBuiltins = builtinModules
      .filter((mod) => !mod.startsWith("node:") && !BARE_NODE_BUILTINS.has(mod))
      .sort();
    assert.deepEqual(missingRuntimeBuiltins, []);
  });

  it("covers every parser visitorKey node type with a key, id, label, or local name slot", () => {
    const { visitorKeys } = tsParser.parseForESLint("");
    const reasonedExceptions = {
      ExportSpecifier:
        "local export { x } is a value read; type and re-export specifiers hit BINDING_PARENTS",
      ImportDefaultSpecifier: "import binding declaration handled by BINDING_PARENTS",
      ImportNamespaceSpecifier: "import binding declaration handled by BINDING_PARENTS",
      ImportSpecifier: "import binding declaration handled by BINDING_PARENTS",
      TSEnumMember:
        "checked before NAME_SLOTS to avoid reading typescript-eslint's deprecated TSEnumMember.computed getter",
    };
    const missing = [];
    for (const [nodeType, keys] of Object.entries(visitorKeys)) {
      for (const slot of keys) {
        if (!["key", "id", "label", "local"].includes(slot)) continue;
        if (NAME_SLOTS[nodeType] === slot || Object.hasOwn(reasonedExceptions, nodeType)) {
          continue;
        }
        missing.push(`${nodeType}.${slot}`);
      }
    }
    assert.deepEqual(missing, []);
  });

  it("keeps ESLint and Oxlint findings identical across all new form fixtures", () => {
    const files = [
      "import-forms-pass.ts",
      "type-imports-clean.ts",
      "namespace-forms.ts",
      "sequence-callees.ts",
      "node-builtins-and-types.ts",
    ];
    const baseOptions = { targets: combinedTargets };
    assertOxlintParity(files, ".oxlintrc-forms.json", baseOptions);
    assertOxlintParity(files, ".oxlintrc-forms-types.json", {
      ...baseOptions,
      includeTypeImports: true,
    });
  });
});

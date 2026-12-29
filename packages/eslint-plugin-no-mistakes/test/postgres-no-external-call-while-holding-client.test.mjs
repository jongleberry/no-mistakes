import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture, messages, plugin } from "./helpers.mjs";

const rule = "postgres-no-external-call-while-holding-client";
const languageOptions = { ecmaVersion: 2024, sourceType: "module" };
const configured = [
  {
    allowModules: ["@example/logger"],
    allowReceivers: ["audit"],
    extraModules: ["@example/pg"],
    externalModules: ["@example/metrics", "@example/logger"],
    poolFactories: ["createPool"],
    transactionHelpers: ["withTransaction"],
  },
];
const factoryOptions = [
  {
    checkoutHelpers: ["borrowClient"],
    transactionHelpers: ["runWithTransaction"],
    transactionFactories: [
      { module: "./db", export: "beginTransaction" },
      { module: "./db", export: "openCustomTransaction", endMethods: ["finish", "abort"] },
    ],
  },
];
const endHelperBaseOptions = [
  {
    externalModules: ["vendor-sdk"],
    transactionFactories: [{ module: "./db", export: "beginTransaction" }],
  },
];
const endHelperOptions = [
  {
    ...endHelperBaseOptions[0],
    transactionEndHelpers: [
      { module: "./postgres-no-external-call-while-holding-client/finalize", export: "finalize" },
    ],
  },
];
const endHelperWithCallbackOptions = [
  {
    ...endHelperOptions[0],
    transactionHelpers: ["runWithTransaction"],
  },
];
const endHelperIndexOptions = [
  {
    ...endHelperBaseOptions[0],
    transactionEndHelpers: [
      {
        module: "./postgres-no-external-call-while-holding-client/finalize",
        export: "finalize",
        transactionArgument: 1,
      },
    ],
  },
];

function externalCase(name, options) {
  return {
    code: fixture(`${rule}/${name}`),
    filename: `${rule}/${name}`,
    options,
    ...(name.endsWith(".ts")
      ? { languageOptions: { parser: tsParser } }
      : name.endsWith(".cjs")
        ? { languageOptions: { sourceType: "script" } }
        : {}),
  };
}

it("snapshots awaited calls outside Postgres while a client is held", async () => {
  const suite = {
    valid: [
      externalCase("foreign-binding.js"),
      externalCase("client-query.js"),
      externalCase("straight-sdk.js", [{ allowModules: ["bullmq"] }]),
      externalCase("straight-sdk.js", [{ allowReceivers: ["queue"] }]),
      externalCase("after-release.js"),
      externalCase("return-fetch.js"),
      externalCase("console-log.js"),
      externalCase("imported-helper.js"),
      externalCase("pool-query.js"),
      externalCase("before-connect.js"),
      externalCase("suppressed.js"),
      externalCase("disabled-file.js"),
      externalCase("imported-factory.js"),
      externalCase("extra-module.ts"),
      externalCase("metrics-module.js"),
      externalCase("allowed-module.js", configured),
      externalCase("allowed-receiver.js", configured),
      externalCase("batch-all.js"),
      externalCase("array-fetch.js"),
      externalCase("shadowed-promise.js"),
      externalCase("local-global-this.js"),
      externalCase("helper-pool-connect.js"),
      externalCase("allowed-queue-helper.js", [{ allowReceivers: ["queue"] }]),
      externalCase("allowed-queue-argument.js", [{ allowReceivers: ["queue"] }]),
      externalCase("allowed-callback.js", [{ allowReceivers: ["queue"] }]),
      externalCase("imported-callback.js"),
      externalCase("other-callee.js"),
      externalCase("pass-pool.js"),
      externalCase("self-invoke.js"),
      externalCase("sequence-query.js"),
      externalCase("sequence-array-discard.js"),
      externalCase("logical-and-left.js"),
      externalCase("helper-release-before-fetch.js"),
      externalCase("stored-promise-after-release.js"),
      externalCase("helper-release-param-before-fetch.js"),
      externalCase("local-object-apply-noop.js"),
      externalCase("ts-this-param-release.ts"),
      externalCase("commonjs-shadowed-require.cjs"),
      externalCase("unknown-callee.js"),
      externalCase("pass-unknown.js"),
      externalCase("untyped-parameter.js"),
      externalCase("allowed-receiver.js"),
      externalCase("reassigned-param-call.js"),
      externalCase("earlier-helper-stored-promise.js"),
      externalCase("callback-member.js"),
      externalCase("generator-iife-return.js"),
      externalCase("callback-bind-member.js"),
      externalCase("helper-uncertain-stored-local.js"),
      externalCase("import-equals-allowed.ts", [
        { externalModules: ["service"], allowReceivers: ["allowedApi"] },
      ]),
      externalCase("import-equals-external.ts", [
        { externalModules: ["service"], allowModules: ["service"] },
      ]),
      externalCase("shadowed-imports.ts", [{ externalModules: ["service"] }]),
      externalCase("factory-after-commit.ts", factoryOptions),
      externalCase("factory-issue-8475-clean.ts", factoryOptions),
      externalCase("factory-const-endings-clean.ts", factoryOptions),
      externalCase("factory-unconfigured-same-name.ts", factoryOptions),
      externalCase("checkout-helper-imported-pool-clean.ts", factoryOptions),
      externalCase("factory-concise-arrow-helpers-clean.ts", factoryOptions),
      externalCase("factory-returned-value-shapes-clean.ts", factoryOptions),
      externalCase("factory-finally-abrupt-clean.ts", factoryOptions),
      externalCase("factory-shadowed-helpers-clean.ts", factoryOptions),
      externalCase("factory-loop-switch-label-clean.ts", factoryOptions),
      externalCase("pool-connect-in-if-and-try.ts"),
      externalCase("pool-connect-in-if-and-try.ts", factoryOptions),
      externalCase("after-exit-declarations-clean.ts"),
      externalCase("after-exit-declarations-clean.ts", factoryOptions),
      externalCase("factory-issue-8472.ts"),
      externalCase("factory-imported-end-helper.ts", endHelperOptions),
      externalCase("factory-imported-end-helper-index.ts", endHelperIndexOptions),
      externalCase(
        "factory-imported-end-helper-partial-path-clean.ts",
        endHelperWithCallbackOptions,
      ),
      externalCase("factory-imported-end-helper-other-tx-clean.ts", endHelperOptions),
      externalCase("nested/factory-imported-end-helper-nested-clean.ts", endHelperOptions),
    ],
    invalid: [
      externalCase("pool-binding.js"),
      externalCase("straight-fetch.js"),
      externalCase("straight-sdk.js"),
      externalCase("import-equals-external.ts", [{ externalModules: ["service"] }]),
      externalCase("esm-direct-external.ts", [{ externalModules: ["service"] }]),
      externalCase("after-exit-declarations.ts"),
      externalCase("after-exit-declarations.ts", factoryOptions),
      externalCase("factory-issue-8472.ts", factoryOptions),
      externalCase("factory-issue-8475.ts", factoryOptions),
      externalCase("factory-const-endings.ts", factoryOptions),
      externalCase("factory-control-flow.ts", factoryOptions),
      externalCase("factory-aliases-and-helpers.ts", factoryOptions),
      externalCase("factory-concise-arrow-helpers.ts", factoryOptions),
      externalCase("factory-returned-value-shapes.ts", factoryOptions),
      externalCase("factory-finally-abrupt.ts", factoryOptions),
      externalCase("factory-shadowed-helpers.ts", factoryOptions),
      externalCase("factory-loop-switch-label.ts", factoryOptions),
      externalCase("factory-edge-coverage.ts", factoryOptions),
      externalCase("checkout-helper-imported-pool.ts", factoryOptions),
      externalCase("factory-imported-end-helper.ts", endHelperBaseOptions),
      externalCase("factory-imported-end-helper-unawaited.ts", endHelperOptions),
      externalCase("factory-imported-end-helper-unawaited-forms.ts", endHelperOptions),
      externalCase("factory-imported-end-helper-partial-path.ts", endHelperOptions),
      externalCase("factory-imported-end-helper-other-tx.ts", endHelperOptions),
      externalCase("factory-imported-end-helper-module-mismatch.ts", endHelperOptions),
      externalCase("nested/factory-imported-end-helper-nested-mismatch.ts", endHelperOptions),
      externalCase("factory-imported-end-helper-index-mismatch.ts", endHelperIndexOptions),
    ],
  };
  await expect(snapshotDocument(snapshotSuite(rule, languageOptions, suite))).toMatchFileSnapshot(
    "snapshots/postgres-no-external-call-while-holding-client.snap",
  );
});

it("exports the rule for explicit opt-in", () => {
  expect(plugin.rules[rule].meta.docs.recommended).toBe(false);
  expect(plugin.configs.recommended.rules[`no-mistakes/${rule}`]).toBeUndefined();
  expect(plugin.configs.strict.rules[`no-mistakes/${rule}`]).toBeUndefined();
});

it("validates external-call options", () => {
  const code = fixture(`${rule}/fetch-held.js`);
  expect(() => messages(code, rule, { allowModules: "ioredis" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { allowReceivers: [1] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { externalModules: "bullmq" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { extraModules: [true] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { poolFactories: "createPool" })).toThrow(/should be array/);
  expect(() => messages(code, rule, { checkoutHelpers: "borrowClient" })).toThrow(
    /should be array/,
  );
  expect(() => messages(code, rule, { transactionFactories: "beginTransaction" })).toThrow(
    /should be array/,
  );
  expect(() => messages(code, rule, { transactionEndHelpers: "finalize" })).toThrow(
    /should be array/,
  );
  expect(() => messages(code, rule, { transactionEndHelpers: [{ module: "./finalize" }] })).toThrow(
    /required property 'export'/,
  );
  expect(() =>
    messages(code, rule, {
      transactionEndHelpers: [
        { module: "./finalize", export: "finalize", transactionArgument: -1 },
      ],
    }),
  ).toThrow(/must be >= 0|should be >= 0/);
  expect(() =>
    messages(code, rule, {
      transactionEndHelpers: [
        { module: "./finalize", export: "finalize", transactionArgument: 1.5 },
      ],
    }),
  ).toThrow(/integer/i);
  expect(() =>
    messages(code, rule, {
      transactionEndHelpers: [{ module: "./finalize", export: "finalize", transactionArgument: 1 }],
    }),
  ).not.toThrow();
  expect(() => messages(code, rule, { transactionFactories: [{ module: "./db" }] })).toThrow(
    /required property 'export'/,
  );
  expect(() =>
    messages(code, rule, {
      transactionFactories: [{ module: "./db", export: "beginTransaction", endMethods: [""] }],
    }),
  ).toThrow(/must NOT have fewer than 1|should NOT be shorter than 1/);
  expect(() =>
    messages(code, rule, {
      transactionFactories: [
        {
          module: "./db",
          export: "beginTransaction",
          rollbackOnDispose: true,
          clientProperty: "client",
        },
      ],
    }),
  ).not.toThrow();
  expect(() => messages(code, rule, { transactionHelpers: [1] })).toThrow(/should be string/);
  expect(() => messages(code, rule, { modules: ["pg"] })).toThrow(/unexpected property/i);
});

it("keeps partial paths, unawaited forms, other transactions, and shadowed bindings held in oxlint", () => {
  const root = mkdtempSync(join(tmpdir(), "pac-oxlint-end-helpers-"));
  try {
    const fixtureDir = resolve(
      __dirname,
      "../../../test-cases/eslint-snippets/fixture/postgres-no-external-call-while-holding-client",
    );
    const expected = {
      "factory-imported-end-helper-partial-path.ts": 17,
      "factory-imported-end-helper-unawaited-forms.ts": 5,
      "factory-imported-end-helper-other-tx.ts": 10,
      "factory-imported-end-helper-module-mismatch.ts": 1,
      "nested/factory-imported-end-helper-nested-mismatch.ts": 1,
      "factory-imported-end-helper-partial-path-clean.ts": 0,
      "factory-imported-end-helper-other-tx-clean.ts": 0,
      "nested/factory-imported-end-helper-nested-clean.ts": 0,
    };
    const files = Object.keys(expected);
    mkdirSync(join(root, "nested"), { recursive: true });
    for (const file of files) {
      copyFileSync(join(fixtureDir, file), join(root, file));
    }
    writeFileSync(
      join(root, ".oxlintrc.json"),
      JSON.stringify({
        jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
        rules: {
          "no-mistakes/postgres-no-external-call-while-holding-client": [
            "error",
            {
              externalModules: ["vendor-sdk"],
              transactionEndHelpers: [{ module: "./finalize", export: "finalize" }],
              transactionHelpers: ["runWithTransaction"],
              transactionFactories: [{ module: "./db", export: "beginTransaction" }],
            },
          ],
        },
      }),
    );
    const result = spawnSync(
      process.execPath,
      [
        resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
        "--config",
        ".oxlintrc.json",
        "--format",
        "json",
        ...files,
      ],
      { cwd: root, encoding: "utf8" },
    );
    assert.notEqual(result.status, 0);
    const code = `no-mistakes(${rule})`;
    const diags = JSON.parse(result.stdout).diagnostics.filter((d) => d.code === code);
    for (const [file, count] of Object.entries(expected)) {
      assert.equal(
        diags.filter((d) => d.filename === file).length,
        count,
        `expected ${count} oxlint findings in ${file}`,
      );
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

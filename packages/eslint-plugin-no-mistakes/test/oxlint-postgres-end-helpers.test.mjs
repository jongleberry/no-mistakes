import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { describe, it } from "vitest";

import { __dirname } from "./helpers.mjs";

const RULE_CODE = "no-mistakes(postgres-no-external-call-while-holding-client)";

describe("oxlint transactionEndHelpers parity", () => {
  it("keeps partial paths, unawaited forms, other transactions, and shadowed bindings held", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-end-helpers-"));
    try {
      const fixtureDir = resolve(
        __dirname,
        "../../../test-cases/eslint-snippets/fixture/postgres-no-external-call-while-holding-client",
      );
      const expected = {
        "factory-imported-end-helper-partial-path.ts": 7,
        "factory-imported-end-helper-unawaited-forms.ts": 5,
        "factory-imported-end-helper-other-tx.ts": 8,
        "factory-imported-end-helper-partial-path-clean.ts": 0,
        "factory-imported-end-helper-other-tx-clean.ts": 0,
      };
      const files = Object.keys(expected);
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
      const diags = JSON.parse(result.stdout).diagnostics.filter((d) => d.code === RULE_CODE);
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
});

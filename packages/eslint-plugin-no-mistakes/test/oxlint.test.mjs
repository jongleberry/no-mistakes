import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";

import { __dirname } from "./helpers.mjs";
import { oxlintFindings, snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";

function runJsonPlugin(filename, source, rules) {
  const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
  try {
    writeFileSync(join(root, filename), source);
    writeFileSync(
      join(root, ".oxlintrc.json"),
      JSON.stringify({
        jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
        rules,
      }),
    );
    return spawnSync(
      process.execPath,
      [
        resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
        "--config",
        ".oxlintrc.json",
        "--format",
        "json",
        filename,
      ],
      { cwd: root, encoding: "utf8" },
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const playwrightLiteralsSource = "<button data-pw={id} />;\n";
const delayedRejectsSource = `import { expect } from "vitest";

async function test() {
  const operation = startOperation();
  await release();
  await expect(operation).rejects.toThrow();
}
`;

describe("oxlint support", () => {
  it("loads the plugin through jsPlugins", () => {
    const result = runJsonPlugin("fixture.jsx", playwrightLiteralsSource, {
      "no-mistakes/playwright-literals": "error",
    });
    assert.notEqual(result.status, 0);
  });

  it("reports const aliases through the plugin", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      writeFileSync(join(root, "fixture.ts"), "const alias = original;\n");
      writeFileSync(
        join(root, ".oxlintrc.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: { "no-mistakes/ts-no-const-aliases": "error" },
        }),
      );
      const result = spawnSync(
        process.execPath,
        [
          resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
          "--config",
          ".oxlintrc.json",
          "fixture.ts",
        ],
        {
          cwd: root,
          encoding: "utf8",
        },
      );
      assert.notEqual(result.status, 0);
      assert.match(`${result.stderr || ""}${result.stdout || ""}`, /const alias|indirection/i);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("reports inline no-op Promise catches through the plugin", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      writeFileSync(join(root, "fixture.ts"), "Promise.resolve().catch(() => {});\n");
      writeFileSync(
        join(root, ".oxlintrc.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: { "no-mistakes/no-inline-noop-promise-catch": "error" },
        }),
      );
      const result = spawnSync(
        process.execPath,
        [
          resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
          "--config",
          ".oxlintrc.json",
          "fixture.ts",
        ],
        {
          cwd: root,
          encoding: "utf8",
        },
      );
      assert.notEqual(result.status, 0);
      assert.match(
        `${result.stderr || ""}${result.stdout || ""}`,
        /no-op Promise catch|noopCatch/i,
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("reports delayed rejection observers through the plugin", () => {
    const result = runJsonPlugin("fixture.ts", delayedRejectsSource, {
      "no-mistakes/test-no-delayed-rejects": "error",
    });
    assert.notEqual(result.status, 0);
  });

  it("snapshots playwright-literals and test-no-delayed-rejects diagnostics", async () => {
    const literals = runJsonPlugin("fixture.jsx", playwrightLiteralsSource, {
      "no-mistakes/playwright-literals": "error",
    });
    const delayed = runJsonPlugin("fixture.ts", delayedRejectsSource, {
      "no-mistakes/test-no-delayed-rejects": "error",
    });
    assert.notEqual(literals.status, 0);
    assert.notEqual(delayed.status, 0);
    await expect(
      snapshotDocument(
        snapshotCases([
          {
            name: "playwright-literals",
            file: "fixture.jsx",
            rule: "playwright-literals",
            findings: oxlintFindings(JSON.parse(literals.stdout).diagnostics, "fixture.jsx"),
          },
          {
            name: "test-no-delayed-rejects",
            file: "fixture.ts",
            rule: "test-no-delayed-rejects",
            findings: oxlintFindings(JSON.parse(delayed.stdout).diagnostics, "fixture.ts"),
          },
        ]),
      ),
    ).toMatchFileSnapshot("snapshots/oxlint.snap");
  });

  it("reports aliased imported calls missing required options", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      writeFileSync(
        join(root, "fixture.ts"),
        'import { validateUrl as checkUrl } from "ssrf-guard/node";\ncheckUrl(url);\n',
      );
      writeFileSync(
        join(root, ".oxlintrc.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: {
            "no-mistakes/require-options-on-imported-call": [
              "error",
              {
                targets: [
                  {
                    sourceSpecifierPatterns: ["ssrf-guard/node"],
                    calleeNamePatterns: ["validateUrl"],
                    optionsPosition: 2,
                    requiredProperties: ["timeoutMs", "signal"],
                  },
                ],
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
          "fixture.ts",
        ],
        {
          cwd: root,
          encoding: "utf8",
        },
      );
      assert.notEqual(result.status, 0);
      assert.match(
        `${result.stderr || ""}${result.stdout || ""}`,
        /statically visible options object|require-options-on-imported-call/i,
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("reports an executor passed into a helper", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      writeFileSync(
        join(root, "fixture.ts"),
        'import { read } from "@example/db";\nrun(read, account);\n',
      );
      writeFileSync(
        join(root, ".oxlintrc.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: {
            "no-mistakes/postgres-no-executor-adapter": [
              "error",
              { importSpecifier: "@example/db" },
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
          "fixture.ts",
        ],
        {
          cwd: root,
          encoding: "utf8",
        },
      );
      assert.notEqual(result.status, 0);
      assert.match(
        `${result.stderr || ""}${result.stdout || ""}`,
        /passes read into a helper|sql`…`/i,
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("rejects definitely undefined required options through the plugin", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      copyFileSync(
        resolve(
          __dirname,
          "../../../test-cases/eslint-plugin/require-options-on-imported-call/fixture/undefined-missing.ts",
        ),
        join(root, "fixture.ts"),
      );
      writeFileSync(
        join(root, ".oxlintrc.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: {
            "no-mistakes/require-options-on-imported-call": [
              "error",
              {
                targets: [
                  {
                    sourceSpecifierPatterns: ["ssrf-guard/node"],
                    calleeNamePatterns: ["validateUrl"],
                    optionsPosition: 2,
                    requiredProperties: ["timeoutMs", "signal"],
                  },
                ],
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
          "fixture.ts",
        ],
        {
          cwd: root,
          encoding: "utf8",
        },
      );
      assert.notEqual(result.status, 0);
      assert.match(
        `${result.stderr || ""}${result.stdout || ""}`,
        /statically visible options object|require-options-on-imported-call/i,
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("runs postgres-no-external-call-while-holding-client on helper release fixtures without crashing", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      copyFileSync(
        resolve(
          __dirname,
          "../../../test-cases/eslint-snippets/fixture/postgres-no-external-call-while-holding-client/helper-release-before-fetch.js",
        ),
        join(root, "clean.js"),
      );
      copyFileSync(
        resolve(
          __dirname,
          "../../../test-cases/eslint-snippets/fixture/postgres-no-external-call-while-holding-client/straight-fetch.js",
        ),
        join(root, "held.js"),
      );
      writeFileSync(
        join(root, ".oxlintrc.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: { "no-mistakes/postgres-no-external-call-while-holding-client": "error" },
        }),
      );
      const result = spawnSync(
        process.execPath,
        [
          resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
          "--config",
          ".oxlintrc.json",
          "clean.js",
          "held.js",
        ],
        { cwd: root, encoding: "utf8" },
      );
      assert.notEqual(result.status, 0);
      assert.match(`${result.stderr || ""}${result.stdout || ""}`, /held\.js/);
      assert.doesNotMatch(`${result.stderr || ""}${result.stdout || ""}`, /clean\.js/);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("matches ESLint on held-client transactionFactories, abrupt finally, hoisted declarations, shadowed helpers, and pool callbacks", () => {
    const root = mkdtempSync(join(tmpdir(), "pac-oxlint-"));
    try {
      const extDir = resolve(
        __dirname,
        "../../../test-cases/eslint-snippets/fixture/postgres-no-external-call-while-holding-client",
      );
      const poolDir = resolve(
        __dirname,
        "../../../test-cases/eslint-snippets/fixture/postgres-no-pool-query-while-holding-client",
      );
      const extReported = [
        "factory-concise-arrow-helpers.ts",
        "factory-returned-value-shapes.ts",
        "after-exit-declarations.ts",
        "factory-finally-abrupt.ts",
        "factory-shadowed-helpers.ts",
        "factory-loop-switch-label.ts",
        "factory-imported-end-helper-unawaited.ts",
      ];
      const extClean = [
        "factory-concise-arrow-helpers-clean.ts",
        "factory-returned-value-shapes-clean.ts",
        "pool-connect-in-if-and-try.ts",
        "after-exit-declarations-clean.ts",
        "factory-finally-abrupt-clean.ts",
        "factory-shadowed-helpers-clean.ts",
        "factory-loop-switch-label-clean.ts",
        "factory-imported-end-helper.ts",
      ];
      for (const file of [...extReported, ...extClean]) {
        copyFileSync(join(extDir, file), join(root, file));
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
                transactionFactories: [
                  { module: "./db", export: "beginTransaction" },
                  {
                    module: "./db",
                    export: "openCustomTransaction",
                    endMethods: ["finish", "abort"],
                  },
                ],
              },
            ],
          },
        }),
      );
      const extRun = spawnSync(
        process.execPath,
        [
          resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
          "--config",
          ".oxlintrc.json",
          "--format",
          "json",
          ...extReported,
          ...extClean,
        ],
        { cwd: root, encoding: "utf8" },
      );
      assert.notEqual(extRun.status, 0);
      const extDiags = JSON.parse(extRun.stdout).diagnostics.filter(
        (d) => d.code === "no-mistakes(postgres-no-external-call-while-holding-client)",
      );
      const extExpected = {
        "factory-concise-arrow-helpers.ts": 5,
        "factory-returned-value-shapes.ts": 32,
        "after-exit-declarations.ts": 5,
        "factory-finally-abrupt.ts": 4,
        "factory-shadowed-helpers.ts": 2,
        "factory-loop-switch-label.ts": 8,
        "factory-imported-end-helper-unawaited.ts": 1,
      };
      for (const [file, count] of Object.entries(extExpected)) {
        assert.equal(
          extDiags.filter((d) => d.filename === file).length,
          count,
          `expected ${count} oxlint findings in ${file}`,
        );
      }
      for (const file of extClean) {
        assert.equal(
          extDiags.filter((d) => d.filename === file).length,
          0,
          `unexpected oxlint finding in ${file}`,
        );
      }

      const poolReported = [
        "transaction-callback-pool-query.js",
        "bare-block-pool-query.js",
        "after-exit-declarations.js",
      ];
      const poolClean = [
        "transaction-callback-pool-query-clean.js",
        "bare-block-pool-query-clean.js",
        "after-exit-declarations-clean.js",
        "pool-connect-in-if-and-try.js",
      ];
      for (const file of [...poolReported, ...poolClean]) {
        copyFileSync(join(poolDir, file), join(root, file));
      }
      writeFileSync(
        join(root, ".oxlintrc-pool.json"),
        JSON.stringify({
          jsPlugins: [{ name: "no-mistakes", specifier: resolve(__dirname, "../src/index.js") }],
          rules: {
            "no-mistakes/postgres-no-pool-query-while-holding-client": [
              "error",
              { transactionHelpers: ["withTransaction"] },
            ],
          },
        }),
      );
      const poolRun = spawnSync(
        process.execPath,
        [
          resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
          "--config",
          ".oxlintrc-pool.json",
          "--format",
          "json",
          ...poolReported,
          ...poolClean,
        ],
        { cwd: root, encoding: "utf8" },
      );
      assert.notEqual(poolRun.status, 0);
      const poolDiags = JSON.parse(poolRun.stdout).diagnostics.filter(
        (d) => d.code === "no-mistakes(postgres-no-pool-query-while-holding-client)",
      );
      for (const file of poolReported) {
        assert.equal(
          poolDiags.filter((d) => d.filename === file).length,
          1,
          `expected 1 oxlint finding in ${file}`,
        );
      }
      for (const file of poolClean) {
        assert.equal(
          poolDiags.filter((d) => d.filename === file).length,
          0,
          `unexpected oxlint finding in ${file}`,
        );
      }
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

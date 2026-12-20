// no-mistakes-disable-file test-correspondence -- exercises Bun and Oxlint hosts through the plugin registry
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";

import { snapshotCases, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { __dirname } from "./helpers.mjs";

const repo = resolve(__dirname, "../../..");
const fixtureRoot = resolve(repo, "test-cases/eslint-snippets/fixture/bun-lint");
const pluginPackage = resolve(__dirname, "..");
const pluginEntry = resolve(pluginPackage, "src/index.js");
const bunBinary = process.env.BUN_BINARY ?? "bun";
const bunVersion = spawnSync(bunBinary, ["--version"], { encoding: "utf8" });
const bunLintHelp =
  bunVersion.status === 0 ? spawnSync(bunBinary, ["lint", "--help"], { encoding: "utf8" }) : null;
const bunAvailable = bunLintHelp?.status === 0;
const cases = [
  ["playwright-literals", "fixture.jsx", "playwright-literals.jsx"],
  ["test-no-delayed-rejects", "fixture.ts", "delayed-rejects.ts"],
];

function writeProject(root, host) {
  mkdirSync(join(root, "node_modules"), { recursive: true });
  symlinkSync(pluginPackage, join(root, "node_modules/eslint-plugin-no-mistakes"), "dir");
  for (const [, filename, source] of cases) {
    copyFileSync(resolve(fixtureRoot, source), join(root, filename));
  }
  if (host === "bun") {
    writeFileSync(
      join(root, "bunfig.toml"),
      '[lint]\nplugins = ["eslint-plugin-no-mistakes"]\n\n[lint.rules]\n"no-mistakes/playwright-literals" = "error"\n"no-mistakes/test-no-delayed-rejects" = "error"\n',
    );
    return;
  }
  writeFileSync(
    join(root, ".oxlintrc.json"),
    JSON.stringify({
      jsPlugins: [{ name: "no-mistakes", specifier: pluginEntry }],
      rules: {
        "no-mistakes/playwright-literals": "error",
        "no-mistakes/test-no-delayed-rejects": "error",
      },
    }),
  );
}

function withProject(callback) {
  const root = mkdtempSync(join(tmpdir(), "no-mistakes-bun-lint-"));
  try {
    for (const host of ["bun", "oxlint"]) {
      mkdirSync(join(root, host));
      writeProject(join(root, host), host);
    }
    return callback(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

function runHosts(root) {
  const files = cases.map(([, filename]) => filename);
  const bun = spawnSync(bunBinary, ["lint", "--no-script", "-f", "json", ...files], {
    cwd: join(root, "bun"),
    encoding: "utf8",
    timeout: 15_000,
  });
  const oxlint = spawnSync(
    process.execPath,
    [
      resolve(repo, "node_modules/oxlint/bin/oxlint"),
      "--config",
      ".oxlintrc.json",
      "--format",
      "json",
      ...files,
    ],
    { cwd: join(root, "oxlint"), encoding: "utf8", timeout: 15_000 },
  );
  return { bun, oxlint };
}

function bunFindings(stdout, filename, rule) {
  const row = JSON.parse(stdout).find((entry) => entry.filePath.endsWith(filename));
  return (row?.messages ?? [])
    .filter((message) => message.ruleId === `no-mistakes/${rule}`)
    .map((message) => ({
      code: message.ruleId,
      column: message.column,
      file: filename,
      line: message.line,
      message: message.message,
    }));
}

function oxlintHostFindings(stdout, filename, rule) {
  return JSON.parse(stdout)
    .diagnostics.filter(
      (diagnostic) =>
        diagnostic.filename.endsWith(filename) && diagnostic.code === `no-mistakes(${rule})`,
    )
    .map((diagnostic) => ({
      code: diagnostic.code,
      column: diagnostic.labels[0].span.column,
      file: filename,
      line: diagnostic.labels[0].span.line,
      message: diagnostic.message,
    }));
}

describe.skipIf(process.platform !== "linux" || (!bunAvailable && !process.env.CI))(
  "bun lint support",
  () => {
    it("loads the plugin and matches Oxlint findings", async () => {
      assert.equal(
        bunAvailable,
        true,
        `Bun is required in CI and can be selected locally with BUN_BINARY: ${bunVersion.stderr}`,
      );
      const { bun, oxlint, rows } = withProject((root) => {
        const results = runHosts(root);
        assert.equal(results.bun.error, undefined);
        assert.equal(results.oxlint.error, undefined);
        assert.equal(results.bun.status, 1, results.bun.stderr);
        assert.equal(results.oxlint.status, 1, results.oxlint.stderr);
        const rows = cases.map(([rule, filename]) => {
          const bunFindingsForCase = bunFindings(results.bun.stdout, filename, rule);
          const oxlintFindingsForCase = oxlintHostFindings(results.oxlint.stdout, filename, rule);
          expect(
            bunFindingsForCase.map(({ line, column, message }) => [line, column, message]),
          ).toEqual(
            oxlintFindingsForCase.map(({ line, column, message }) => [line, column, message]),
          );
          return {
            name: rule,
            file: filename,
            rule,
            findings: bunFindingsForCase,
            oxlint: oxlintFindingsForCase,
          };
        });
        return { ...results, rows };
      });
      assert.equal(bun.stderr.includes("Error running JS plugin"), false);
      assert.equal(oxlint.stderr.includes("Error running JS plugin"), false);
      await expect(
        snapshotDocument({
          bun: snapshotCases(rows),
          oxlint: snapshotCases(
            rows.map((row) => ({ ...row, findings: row.oxlint, oxlint: undefined })),
          ),
        }),
      ).toMatchFileSnapshot("snapshots/bun-lint.snap");
    });
  },
);

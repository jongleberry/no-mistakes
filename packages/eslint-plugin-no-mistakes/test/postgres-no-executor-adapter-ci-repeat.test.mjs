import { dirname, resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it, vi } from "vitest";
import { languageOptionsFindings } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

const filename = resolve(
  __dirname,
  "../../../test-cases/eslint-snippets/fixture/executor-target/options.ts",
);

function lintTyped() {
  return languageOptionsFindings({
    code: fixture("executor-target/options.ts"),
    rule: "postgres-no-executor-adapter",
    options: [{ importSpecifier: "@example/db", executorTypeNames: ["QueryExecutor"] }],
    filename,
    languageOptions: {
      parser: tsParser,
      sourceType: "module",
      parserOptions: { project: resolve(dirname(filename), "tsconfig.json") },
    },
  });
}

// tests/js/setup.js pins single-run off so a CI=true runner matches a local run.
it("keeps type information when a CI runner parses one fixture repeatedly", () => {
  vi.stubEnv("CI", "true");
  try {
    const first = lintTyped();
    expect(lintTyped()).toEqual(first);
    expect(first.filter((finding) => finding.line >= 10 && finding.line <= 12)).toEqual([]);
  } finally {
    vi.unstubAllEnvs();
  }
});

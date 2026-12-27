import { expect, it } from "vitest";
import { fixture } from "./helpers.mjs";
import { pluginFindings } from "./diagnostic-snapshot.mjs";

const rules = {
  "test-no-skips": undefined,
  "no-vitest-sequential": undefined,
  "test-no-config-mirror-assertion": undefined,
  "test-no-style-class-assertion": undefined,
  "vitest-mock-test-file-naming": undefined,
  "test-no-async-to-throw": undefined,
  "test-no-wall-time-assertions": undefined,
  "test-no-unfailable-assertion": undefined,
  "test-no-delayed-rejects": undefined,
  "vitest-timeout-cap": undefined,
  "module-mock-preserve-exports": undefined,
  "module-mock-boundary": undefined,
  "test-no-shared-state": undefined,
  "test-no-error-message-matching": undefined,
  "test-no-fixed-temp-paths": undefined,
  "test-no-nullish-tolerant-assertion": undefined,
  "test-no-typed-enqueue-fake": {
    singleExportPattern: "^enqueue[A-Z]",
    moduleGlobs: ["@app/jobs"],
  },
  "async-call-disposition": {
    targets: [{ sourceSpecifierPatterns: ["@app/jobs"], calleeNamePatterns: ["enqueueEmail"] }],
  },
  "no-import-only-test-files": undefined,
};

for (const name of [
  "vitest",
  "bun",
  "native",
  "controls",
  "aggregate",
  "mirror-vitest",
  "mirror-bun",
  "mirror-native",
]) {
  it(`checks ${name} bindings`, async () => {
    const source = fixture(`bun-test/${name}.ts`);
    const findings = Object.fromEntries(
      Object.entries(rules).map(([rule, options]) => [
        rule,
        pluginFindings(source, rule, options, "suite.test.ts"),
      ]),
    );
    await expect(JSON.stringify(findings, null, 2)).toMatchFileSnapshot(
      `./snapshots/bun-test/${name}.snap`,
    );
  });
}

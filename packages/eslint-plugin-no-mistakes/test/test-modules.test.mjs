import { resolve } from "node:path";
import { expect, it } from "vitest";
import { __dirname, fixture, lint } from "./helpers.mjs";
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
  "observers",
  "registration",
  "destructured",
  "forwarded",
  "hoisted",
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

it("accepts a mock filename for destructured Bun module replacement", () => {
  expect(
    pluginFindings(
      fixture("bun-test/destructured.ts"),
      "vitest-mock-test-file-naming",
      undefined,
      "suite.mock.test.ts",
    ),
  ).toEqual([]);
});

it("checks focus before or after an allowed Bun condition", () => {
  const findings = pluginFindings(
    fixture("bun-test/registration.ts"),
    "test-no-skips",
    { allow: ["runIf", "todo"] },
    "suite.test.ts",
  );
  expect(findings.map((finding) => finding.column)).toEqual([18, 21, 12]);
});

it("keeps Bun query suggestions independent of neighboring Vitest setup", async () => {
  const name = "test-no-unfailable-assertion/jest-dom-setup/bun.test.ts";
  const filename = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", name);
  const findings = lint(
    fixture(name),
    { "no-mistakes/test-no-unfailable-assertion": "error" },
    filename,
  );
  expect(findings.map((finding) => finding.suggestions[0].fix.text)).toEqual([
    'screen.getByText("Save")',
  ]);
  await expect(JSON.stringify(findings, null, 2)).toMatchFileSnapshot(
    "./snapshots/bun-test/query-fix.snap",
  );
});

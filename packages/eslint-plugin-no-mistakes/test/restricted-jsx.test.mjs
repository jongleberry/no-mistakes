import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { __dirname, fixture, lint, oxlintBin, plugin, runOxlint } from "./helpers.mjs";

const cwd = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture/restricted-jsx");
const defaultConfig = resolve(cwd, ".oxlintrc.json");
const spreadConfig = resolve(cwd, ".oxlintrc-spread.json");
const defaultRules = JSON.parse(fixture("restricted-jsx/.oxlintrc.json")).rules;
const spreadRules = JSON.parse(fixture("restricted-jsx/.oxlintrc-spread.json")).rules;

const defaultFiles = [
  "issue-examples.tsx",
  "imports.tsx",
  "attributes.tsx",
  "children.tsx",
  "spreads-and-undefined.tsx",
  "suppressed.tsx",
  "file-suppressed.tsx",
];

function collectParity(config, rules, files) {
  const result = runOxlint({ cwd, config, files });
  expect(result.status, result.stderr + result.stdout).toBe(1);
  const findings = {};
  for (const file of files) {
    const source = fixture(`restricted-jsx/${file}`);
    const eslint = lint(source, rules, file).map((m) => [m.line, m.column, m.messageId, m.message]);
    const oxlint = result
      .forFile(file, "restricted-jsx")
      .map((m) => [m.labels[0].span.line, m.labels[0].span.column, m.message]);
    expect(oxlint.slice().sort(), file).toEqual(
      eslint.map(([line, column, , message]) => [line, column, message]).sort(),
    );
    findings[file] = eslint;
  }
  return findings;
}

describe("restricted-jsx", () => {
  it("enforces element bans, attribute values, imported component props, and suppressions in ESLint and Oxlint", async () => {
    const findings = collectParity(defaultConfig, defaultRules, defaultFiles);
    expect(findings["file-suppressed.tsx"]).toEqual([]);
    await expect(JSON.stringify(findings, null, 2)).toMatchFileSnapshot(
      "./snapshots/restricted-jsx.snap",
    );
  });

  it("reports spreads that may supply or overwrite a required prop only when reportSpread is enabled", async () => {
    const findings = collectParity(spreadConfig, spreadRules, ["spreads-and-undefined.tsx"]);
    await expect(JSON.stringify(findings, null, 2)).toMatchFileSnapshot(
      "./snapshots/restricted-jsx-spread.snap",
    );
  });

  it("collapses identical messages on one element and reports distinct required props separately", () => {
    const source = fixture("restricted-jsx/issue-examples.tsx");
    const findings = lint(
      source,
      {
        "no-mistakes/restricted-jsx": [
          "error",
          {
            targets: [
              { element: "main", message: "Use layout." },
              { element: "main", message: "Use layout." },
              {
                source: "@acme/ui",
                imported: "Markdown",
                requiredProp: "lang",
                message: "Pass lang.",
              },
              {
                source: "@acme/ui",
                imported: "Markdown",
                requiredProp: "dir",
                message: "Pass dir.",
              },
            ],
          },
        ],
      },
      "issue-examples.tsx",
    );
    expect(findings.map((m) => [m.line, m.messageId, m.message])).toEqual([
      [7, "restricted", "Use layout."],
      [8, "restricted", "Use layout."],
      [13, "restricted", "Pass lang."],
      [13, "restricted", "Pass dir."],
      [14, "restricted", "Pass lang."],
      [14, "restricted", "Pass dir."],
      [28, "restricted", "Pass dir."],
      [29, "restricted", "Pass dir."],
    ]);
  });

  it("stays inert when enabled with no options object", () => {
    const source = fixture("restricted-jsx/issue-examples.tsx");
    expect(lint(source, { "no-mistakes/restricted-jsx": "error" }, "issue-examples.tsx")).toEqual(
      [],
    );
  });

  it("rejects invalid options at ESLint config load", () => {
    const source = fixture("restricted-jsx/issue-examples.tsx");
    const invalidConfigs = [
      null,
      [],
      {},
      { targets: [] },
      { targets: [null] },
      { targets: [{ element: "main", message: "Use layout." }], extra: true },
      { targets: [{ element: "main" }] },
      { targets: [{ element: "main", message: "" }] },
      { targets: [{ message: "Missing selector." }] },
      { targets: [{ element: "main", source: "@acme/ui", imported: "Main", message: "Both." }] },
      { targets: [{ source: "@acme/ui", requiredProp: "lang", message: "Missing imported." }] },
      { targets: [{ imported: "Markdown", requiredProp: "lang", message: "Missing source." }] },
      { targets: [{ source: "", imported: "Markdown", message: "Empty source." }] },
      { targets: [{ element: "Markdown", message: "Uppercase element." }] },
      { targets: [{ element: "script", attribute: "type", message: "Missing value." }] },
      { targets: [{ element: "script", value: "application/ld+json", message: "Missing attr." }] },
      { targets: [{ element: "script", attribute: "", value: "x", message: "Empty attr." }] },
      { targets: [{ element: "script", requiredProp: "", message: "Empty requiredProp." }] },
      {
        targets: [
          { element: "script", requiredProp: "nonce", reportSpread: "yes", message: "Bad bool." },
        ],
      },
      {
        targets: [
          {
            element: "script",
            attribute: "type",
            value: "application/ld+json",
            requiredProp: "nonce",
            message: "Both conditions.",
          },
        ],
      },
      { targets: [{ element: "main", reportSpread: true, message: "No requiredProp." }] },
      { targets: [{ element: "main", message: "Unknown key.", extra: 1 }] },
      {
        targets: [
          { element: "script", attribute: "type", value: { nested: 1 }, message: "Non-literal." },
        ],
      },
    ];
    for (const option of invalidConfigs) {
      expect(
        () =>
          lint(source, { "no-mistakes/restricted-jsx": ["error", option] }, "issue-examples.tsx"),
        JSON.stringify(option),
      ).toThrow();
      expect(
        () => plugin.rules["restricted-jsx"].create({ options: [option] }),
        `direct create: ${JSON.stringify(option)}`,
      ).toThrow();
    }
    expect(() =>
      plugin.rules["restricted-jsx"].create({
        options: [{ targets: [{ element: "main", message: "a" }] }, {}],
      }),
    ).toThrow(/at most one/);
    expect(() =>
      plugin.rules["restricted-jsx"].create({
        options: [{ targets: [{ element: "script", attribute: "x", value: NaN, message: "a" }] }],
      }),
    ).toThrow(/finite number/);
  });

  it("rejects invalid options at Oxlint config load", () => {
    for (const config of [
      "oxlint-invalid-missing-message.json",
      "oxlint-invalid-both-selectors.json",
      "oxlint-invalid-uppercase-element.json",
      "oxlint-invalid-report-spread.json",
    ]) {
      const result = spawnSync(
        process.execPath,
        [
          oxlintBin,
          "--format",
          "default",
          "--config",
          resolve(cwd, config),
          resolve(cwd, "issue-examples.tsx"),
        ],
        { encoding: "utf8" },
      );
      expect(result.error, result.stderr).toBeUndefined();
      expect(result.status, config).not.toBe(0);
      expect(`${result.stdout}\n${result.stderr}`, config).toMatch(
        /restricted-jsx|message|element|reportSpread|source/i,
      );
    }
  });
});

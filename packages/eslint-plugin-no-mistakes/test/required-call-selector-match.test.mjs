import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { __dirname, lint, messages } from "./helpers.mjs";

const RULE = "require-options-on-imported-call";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-plugin", RULE, "fixture");

function readFixture(name) {
  return readFileSync(resolve(fixtureRoot, name), "utf8");
}

function loadConfig(name) {
  const config = JSON.parse(readFileSync(resolve(fixtureRoot, name), "utf8"));
  return config.rules[`no-mistakes/${RULE}`][1];
}

function runOxlint(configName, files) {
  const result = spawnSync(
    process.execPath,
    [
      resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(fixtureRoot, configName),
      "--format",
      "json",
      ...files.map((file) => resolve(fixtureRoot, file)),
    ],
    { encoding: "utf8" },
  );
  assert.equal(result.error, undefined, result.stderr);
  const report = JSON.parse(result.stdout || "{}");
  const grouped = new Map(files.map((file) => [file, []]));
  for (const diagnostic of report.diagnostics || []) {
    if (!diagnostic.code?.includes(RULE)) continue;
    const name = diagnostic.filename?.split(/[\\/]/).pop();
    assert.ok(grouped.has(name), diagnostic.filename);
    grouped.get(name).push(diagnostic);
  }
  return grouped;
}

describe("required-call-selector-match (#8511)", () => {
  it("matches ** named-suffix receivers on call, awaited call, and this roots", async () => {
    const options = loadConfig(".oxlintrc.receiver-suffix.json");
    const valid = lint(
      readFixture("receiver-suffix-valid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", options] },
      resolve(fixtureRoot, "receiver-suffix-valid.ts"),
    );
    assert.deepEqual(valid, []);

    const invalid = lint(
      readFixture("receiver-suffix-invalid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", options] },
      resolve(fixtureRoot, "receiver-suffix-invalid.ts"),
    );
    assert.ok(invalid.length > 0);
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/required-call-receiver-suffix.snap");

    const oxlint = runOxlint(".oxlintrc.receiver-suffix.json", [
      "receiver-suffix-invalid.ts",
      "receiver-suffix-valid.ts",
    ]);
    assert.deepEqual(
      oxlint.get("receiver-suffix-valid.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      [],
    );
    assert.deepEqual(
      oxlint.get("receiver-suffix-invalid.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      invalid.map((m) => [m.line, m.message]),
    );
  });

  it("keeps non-** patterns, bare **, wildcard suffixes, and regexes static-only", () => {
    const code = `
getClient().responses.create({ model });
getClient().beta.responses.create({ model });
(await getAsyncClient()).responses.create({ model });
this.client.responses.create({ model });
`;
    for (const pattern of [
      "*.responses",
      "*.*.responses",
      "client.responses",
      "this.responses",
      "/responses$/",
      "**",
      "**.*",
      "**.res*",
      "client.**.responses",
      "**.responses.*",
    ]) {
      const found = messages(
        code,
        RULE,
        {
          targets: [
            {
              receiverPatterns: [pattern],
              calleeNamePatterns: ["create"],
              optionsPosition: 1,
              requiredProperties: ["safety_identifier"],
            },
          ],
        },
        "dynamic-roots.ts",
      );
      assert.deepEqual(found, [], `pattern ${pattern} should not match dynamic roots`);
    }
  });

  it("matches localNamePatterns on parameter and destructured-from-parameter helpers", async () => {
    const options = loadConfig(".oxlintrc.local-callee.json");
    const valid = lint(
      readFixture("local-callee-valid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", options] },
      resolve(fixtureRoot, "local-callee-valid.ts"),
    );
    assert.deepEqual(valid, []);

    const invalid = lint(
      readFixture("local-callee-invalid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", options] },
      resolve(fixtureRoot, "local-callee-invalid.ts"),
    );
    assert.ok(invalid.length > 0);
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/required-call-local-callee.snap");

    const oxlint = runOxlint(".oxlintrc.local-callee.json", [
      "local-callee-invalid.ts",
      "local-callee-valid.ts",
    ]);
    assert.deepEqual(
      oxlint.get("local-callee-valid.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      [],
    );
    assert.deepEqual(
      oxlint.get("local-callee-invalid.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      invalid.map((m) => [m.line, m.message]),
    );
  });

  it("supports multi-segment **.beta.responses suffixes and sibling conflicts on local targets", () => {
    const suffixCode = `
getClient().beta.responses.create({ model });
getClient().responses.create({ model });
`;
    assert.deepEqual(
      messages(
        suffixCode,
        RULE,
        {
          targets: [
            {
              receiverPatterns: ["**.beta.responses"],
              calleeNamePatterns: ["create"],
              optionsPosition: 1,
              requiredProperties: ["safety_identifier"],
            },
          ],
        },
        "multi-suffix.ts",
      ),
      ["missingOptions"],
    );

    const localSibling = `
function run(createHelper) {
  createHelper({ mode: "debounce", ttl: 1 });
  createHelper({ mode: "debounce" });
}
`;
    assert.deepEqual(
      messages(
        localSibling,
        RULE,
        {
          targets: [
            {
              localNamePatterns: ["createHelper"],
              optionsPosition: 1,
              forbiddenSiblingOptions: [
                { whenProperty: "mode", whenValue: "debounce", forbidProperty: "ttl" },
              ],
            },
          ],
        },
        "local-sibling.ts",
      ),
      ["forbiddenSiblingOption"],
    );
  });

  it("respects checkedPathPatterns and allowedPathPatterns for dynamic receivers and local targets", () => {
    const dynamicCode = "getClient().responses.create({ model });\n";
    const dynamicOpts = {
      targets: [
        {
          receiverPatterns: ["**.responses"],
          calleeNamePatterns: ["create"],
          optionsPosition: 1,
          requiredProperties: ["safety_identifier"],
        },
      ],
      checkedPathPatterns: ["agents/**"],
      allowedPathPatterns: ["agents/skip.ts"],
    };
    assert.deepEqual(messages(dynamicCode, RULE, dynamicOpts, "web/app.ts"), []);
    assert.deepEqual(messages(dynamicCode, RULE, dynamicOpts, "agents/skip.ts"), []);
    assert.deepEqual(messages(dynamicCode, RULE, dynamicOpts, "agents/run.ts"), ["missingOptions"]);

    const localCode = "function run(createHelper) { return createHelper({ model }); }\n";
    const localOpts = {
      targets: [
        {
          localNamePatterns: ["createHelper"],
          optionsPosition: 1,
          requiredProperties: ["safety_identifier"],
        },
      ],
      checkedPathPatterns: ["agents/**"],
      allowedPathPatterns: ["agents/skip.ts"],
    };
    assert.deepEqual(messages(localCode, RULE, localOpts, "web/app.ts"), []);
    assert.deepEqual(messages(localCode, RULE, localOpts, "agents/skip.ts"), []);
    assert.deepEqual(messages(localCode, RULE, localOpts, "agents/run.ts"), ["missingOptions"]);
  });

  it("rejects invalid localNamePatterns configs and leaves globalNamePatterns unchanged", () => {
    const code = "function run(createHelper) { return createHelper({ model }); }\n";
    for (const bad of [
      { localNamePatterns: [], optionsPosition: 1, requiredProperties: ["safety_identifier"] },
      { localNamePatterns: ["/[/"], optionsPosition: 1, requiredProperties: ["safety_identifier"] },
      {
        localNamePatterns: ["createHelper"],
        globalNamePatterns: ["createHelper"],
        optionsPosition: 1,
        requiredProperties: ["safety_identifier"],
      },
      {
        localNamePatterns: ["createHelper"],
        receiverPatterns: ["**.responses"],
        calleeNamePatterns: ["create"],
        optionsPosition: 1,
        requiredProperties: ["safety_identifier"],
      },
      {
        sourceSpecifierPatterns: ["@fixture/ai"],
        calleeNamePatterns: ["createHelper"],
        localNamePatterns: ["createHelper"],
        optionsPosition: 1,
        requiredProperties: ["safety_identifier"],
      },
    ]) {
      assert.throws(
        () => messages(code, RULE, { targets: [bad] }, "bad-local.ts"),
        /schema|oneOf|pattern|minItems/i,
      );
    }

    const globalOnParam = `
function run(createHelper, deps) {
  const { createHelper: fromDeps } = deps;
  createHelper({ model });
  fromDeps({ model });
}
`;
    assert.deepEqual(
      messages(
        globalOnParam,
        RULE,
        {
          targets: [
            {
              globalNamePatterns: ["createHelper"],
              optionsPosition: 1,
              requiredProperties: ["safety_identifier"],
            },
          ],
        },
        "global-param.ts",
      ),
      [],
    );
  });
});

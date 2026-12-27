import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { __dirname, lint, messages } from "./helpers.mjs";

const RULE = "require-options-on-imported-call";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-plugin", RULE, "fixture");
const configPath = ".oxlintrc.sibling-conflicts.json";
const oxlintConfig = JSON.parse(readFileSync(resolve(fixtureRoot, configPath), "utf8"));
const ruleOptions = oxlintConfig.rules[`no-mistakes/${RULE}`][1];

function readFixture(name) {
  return readFileSync(resolve(fixtureRoot, name), "utf8");
}

function runOxlint(files, config = configPath) {
  const result = spawnSync(
    process.execPath,
    [
      resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(fixtureRoot, config),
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

describe("require-options-on-imported-call forbiddenSiblingOptions", () => {
  it("reports sibling option conflicts and stays silent on clean twins", async () => {
    const valid = lint(
      readFixture("sibling-conflicts-valid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
      resolve(fixtureRoot, "sibling-conflicts-valid.ts"),
    );
    assert.deepEqual(valid, []);

    const invalid = lint(
      readFixture("sibling-conflicts-invalid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
      resolve(fixtureRoot, "sibling-conflicts-invalid.ts"),
    );
    assert.ok(invalid.length > 0);
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/imported-call-sibling-conflicts.snap");
  });

  it("matches oxlint jsPlugins on sibling conflict fixtures", () => {
    const files = ["sibling-conflicts-invalid.ts", "sibling-conflicts-valid.ts"];
    const oxlint = runOxlint(files);
    for (const file of files) {
      const eslint = lint(
        readFixture(file),
        { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
        resolve(fixtureRoot, file),
      );
      assert.deepEqual(
        oxlint.get(file).map((d) => [d.labels?.[0]?.span?.line, d.message]),
        eslint.map((m) => [m.line, m.message]),
        file,
      );
    }
  });

  it("uses target or top-level message when requiredProperties is omitted", () => {
    const code =
      'import { enqueue } from "@fixture/jobs";\nenqueue({ mode: "debounce", ttl: 1 });\n';
    const target = {
      sourceSpecifierPatterns: ["@fixture/jobs"],
      calleeNamePatterns: ["enqueue"],
      optionsPosition: 1,
      forbiddenSiblingOptions: [
        { whenProperty: "mode", whenValue: "debounce", forbidProperty: "ttl" },
      ],
    };
    const withTargetMessage = lint(
      code,
      { [`no-mistakes/${RULE}`]: ["error", { targets: [{ ...target, message: "Target msg" }] }] },
      "msg.ts",
    );
    assert.deepEqual(
      withTargetMessage.map((m) => [m.messageId, m.message]),
      [["customOptions", "Target msg"]],
    );
    const withTopMessage = lint(
      code,
      { [`no-mistakes/${RULE}`]: ["error", { message: "Top msg", targets: [target] }] },
      "msg.ts",
    );
    assert.deepEqual(
      withTopMessage.map((m) => [m.messageId, m.message]),
      [["customOptions", "Top msg"]],
    );
  });

  it("deduplicates overlapping targets that share the same conflict", () => {
    const code =
      'import { enqueue } from "@fixture/jobs";\nenqueue({ mode: "debounce", ttl: 1 });\n';
    const conflict = { whenProperty: "mode", whenValue: "debounce", forbidProperty: "ttl" };
    const found = messages(
      code,
      RULE,
      {
        targets: [
          {
            sourceSpecifierPatterns: ["@fixture/jobs"],
            calleeNamePatterns: ["enqueue"],
            optionsPosition: 1,
            forbiddenSiblingOptions: [conflict],
          },
          {
            sourceSpecifierPatterns: ["@fixture/*"],
            calleeNamePatterns: ["enqueue"],
            optionsPosition: 1,
            forbiddenSiblingOptions: [conflict],
          },
        ],
      },
      "dedupe.ts",
    );
    assert.deepEqual(found, ["forbiddenSiblingOption"]);
  });

  it("respects checkedPathPatterns and allowedPathPatterns", () => {
    const code =
      'import { enqueue } from "@fixture/jobs";\nenqueue({ mode: "debounce", ttl: 1 });\n';
    const base = {
      targets: [
        {
          sourceSpecifierPatterns: ["@fixture/jobs"],
          calleeNamePatterns: ["enqueue"],
          optionsPosition: 1,
          forbiddenSiblingOptions: [
            { whenProperty: "mode", whenValue: "debounce", forbidProperty: "ttl" },
          ],
        },
      ],
    };
    assert.deepEqual(
      messages(code, RULE, { ...base, checkedPathPatterns: ["queues/**"] }, "web/app.ts"),
      [],
    );
    assert.deepEqual(
      messages(code, RULE, { ...base, checkedPathPatterns: ["queues/**"] }, "queues/job.ts"),
      ["forbiddenSiblingOption"],
    );
    assert.deepEqual(
      messages(
        code,
        RULE,
        { ...base, checkedPathPatterns: ["queues/**"], allowedPathPatterns: ["queues/skip.ts"] },
        "queues/skip.ts",
      ),
      [],
    );
  });

  it("rejects invalid sibling conflict configs at load time", () => {
    const code = 'import { enqueue } from "@fixture/jobs";\nenqueue({});\n';
    const baseTarget = {
      sourceSpecifierPatterns: ["@fixture/jobs"],
      calleeNamePatterns: ["enqueue"],
      optionsPosition: 1,
    };
    assert.throws(
      () =>
        messages(
          code,
          RULE,
          {
            targets: [
              {
                ...baseTarget,
                forbiddenSiblingOptions: [
                  { whenProperty: "mode", whenValue: "debounce", forbidProperty: "mode" },
                ],
              },
            ],
          },
          "bad.ts",
        ),
      /different sibling properties/i,
    );
    assert.throws(
      () =>
        messages(
          code,
          RULE,
          {
            targets: [
              {
                ...baseTarget,
                forbiddenSiblingOptions: [
                  {
                    objectPath: "a..b",
                    whenProperty: "mode",
                    whenValue: "debounce",
                    forbidProperty: "ttl",
                  },
                ],
              },
            ],
          },
          "bad.ts",
        ),
      /empty segment/i,
    );
    assert.throws(
      () =>
        messages(
          code,
          RULE,
          {
            targets: [
              {
                ...baseTarget,
                forbiddenSiblingOptions: [
                  {
                    objectPath: Array.from({ length: 17 }, (_, i) => `k${i}`),
                    whenProperty: "mode",
                    whenValue: "debounce",
                    forbidProperty: "ttl",
                  },
                ],
              },
            ],
          },
          "bad.ts",
        ),
      /more than 16 items|maximum/i,
    );
    assert.throws(
      () =>
        messages(
          code,
          RULE,
          {
            targets: [
              {
                ...baseTarget,
                forbiddenSiblingOptions: [
                  {
                    objectPath: Array.from({ length: 17 }, (_, i) => `k${i}`).join("."),
                    whenProperty: "mode",
                    whenValue: "debounce",
                    forbidProperty: "ttl",
                  },
                ],
              },
            ],
          },
          "bad.ts",
        ),
      /maximum/i,
    );
    assert.throws(
      () => messages(code, RULE, { targets: [baseTarget] }, "bad.ts"),
      /anyOf|required/i,
    );
    assert.throws(
      () =>
        messages(
          code,
          RULE,
          {
            targets: [
              {
                ...baseTarget,
                forbiddenSiblingOptions: [
                  {
                    whenProperty: "mode",
                    whenValue: "debounce",
                    forbidProperty: "ttl",
                    extra: true,
                  },
                ],
              },
            ],
          },
          "bad.ts",
        ),
      /additional properties|extra/i,
    );
  });
});

describe("standalone sibling checks", () => {
  const config = ".oxlintrc.standalone.json";
  const options = JSON.parse(readFixture(config)).rules[`no-mistakes/${RULE}`][1];
  const code = readFixture("standalone.ts");
  function check(settings, name = "standalone.ts") {
    return lint(code, { [`no-mistakes/${RULE}`]: ["error", settings] }, resolve(fixtureRoot, name));
  }

  it("combines object and receiver checks in ESLint and oxlint", async () => {
    const found = check(options);
    assert.deepEqual(
      found.map((m) => m.line),
      [1, 2, 3, 4, 5, 6, 7, 33, 34, 53, 54, 105, 106, 119],
    );
    await expect(
      found.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/imported-call-standalone.snap");
    assert.deepEqual(
      runOxlint(["standalone.ts"], config)
        .get("standalone.ts")
        .map((d) => [d.labels[0].span.line, d.message]),
      found.map((m) => [m.line, m.message]),
    );
  });

  it("honors file filters, nested paths and custom messages without call targets", () => {
    const [entry] = options.forbiddenSiblingOptions;
    const settings = { ...options, targets: [], message: "Avoid delay" };
    assert.deepEqual(check(settings, "other.ts"), []);
    assert.deepEqual(check(settings, "standalone-skip.ts"), []);
    assert.deepEqual(
      check(settings).map((m) => m.message),
      Array(10).fill("Avoid delay"),
    );
    assert.deepEqual(
      check({
        forbiddenSiblingOptions: [{ ...entry, objectPath: "settings", message: "Nested" }],
      }).map((m) => [m.line, m.message]),
      [[7, "Nested"]],
    );
  });
});

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { __dirname, lint, messages, plugin } from "./helpers.mjs";

const RULE = "no-fixed-string-catch-report";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", RULE);
const oxlintConfig = JSON.parse(readFileSync(resolve(fixtureRoot, ".oxlintrc.json"), "utf8"));
const ruleOptions = oxlintConfig.rules[`no-mistakes/${RULE}`][1];

function readFixture(name) {
  return readFileSync(resolve(fixtureRoot, name), "utf8");
}

function runOxlint(files) {
  const result = spawnSync(
    process.execPath,
    [
      resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
      "--config",
      resolve(fixtureRoot, ".oxlintrc.json"),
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

describe(RULE, () => {
  it("reports fixed-string reporter calls in catches that never use the error", async () => {
    const valid = lint(
      readFixture("valid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
      resolve(fixtureRoot, "valid.ts"),
    );
    assert.deepEqual(valid, []);

    const invalid = lint(
      readFixture("invalid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
      resolve(fixtureRoot, "invalid.ts"),
    );
    assert.ok(invalid.length > 0);
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/no-fixed-string-catch-report.snap");
  });

  it("matches oxlint jsPlugins on saved fixtures", () => {
    const files = ["invalid.ts", "valid.ts", "suppressions.ts", "suppression-file.ts"];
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

  it("supports suppressions, custom messages, and path scoping", () => {
    assert.deepEqual(
      lint(
        readFixture("suppressions.ts"),
        { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
        resolve(fixtureRoot, "suppressions.ts"),
      ).map((m) => m.line),
      [9],
    );
    assert.deepEqual(
      lint(
        readFixture("suppression-file.ts"),
        { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
        resolve(fixtureRoot, "suppression-file.ts"),
      ),
      [],
    );
    const code = 'try { run(); } catch (e) { toast.error("Failed"); }\n';
    const custom = lint(
      code,
      {
        [`no-mistakes/${RULE}`]: [
          "error",
          { reporters: [{ callee: "toast.error", message: "Include error details." }] },
        ],
      },
      "src/app.ts",
    );
    assert.deepEqual(
      custom.map((m) => [m.messageId, m.message]),
      [["customMessage", "Include error details."]],
    );
    const topCustom = lint(
      code,
      { [`no-mistakes/${RULE}`]: ["error", { reporters: ["toast.error"], message: "Top msg." }] },
      "src/app.ts",
    );
    assert.deepEqual(
      topCustom.map((m) => [m.messageId, m.message]),
      [["customMessage", "Top msg."]],
    );
    assert.deepEqual(
      messages(
        code,
        RULE,
        { reporters: ["toast.error"], checkedPathPatterns: ["app/**"] },
        "lib/helper.ts",
      ),
      [],
    );
    assert.deepEqual(
      messages(
        code,
        RULE,
        {
          reporters: ["toast.error"],
          checkedPathPatterns: ["app/**"],
          allowedPathPatterns: ["app/skip.ts"],
        },
        "app/skip.ts",
      ),
      [],
    );
  });

  it("is a no-op with no reporters and rejects malformed configs", () => {
    const code = 'try { run(); } catch (e) { toast.error("Failed"); }\n';
    assert.deepEqual(messages(code, RULE, undefined, "a.ts"), []);
    assert.deepEqual(messages(code, RULE, { reporters: [] }, "a.ts"), []);
    for (const bad of [
      { reporters: ["toast..error"] },
      { reporters: ["*"] },
      { reporters: ["toast.*"] },
      { reporters: [{ source: "pkg", imported: "toast", member: "*.error" }] },
      { reporters: [Array.from({ length: 17 }, (_, i) => `s${i}`).join(".")] },
      { reporters: ["toast.error"], unknownKey: true },
    ]) {
      assert.throws(
        () => messages(code, RULE, bad, "a.ts"),
        /segment|wildcard|maximum|schema|additional/i,
      );
    }
  });

  it("is opt-in and excluded from recommended and strict presets", () => {
    assert.ok(plugin.rules[RULE]);
    assert.equal(plugin.rules[RULE].meta.docs.recommended, false);
    assert.equal(plugin.configs.recommended.rules[`no-mistakes/${RULE}`], undefined);
    assert.equal(plugin.configs.strict.rules[`no-mistakes/${RULE}`], undefined);
  });

  it("matches written paths, repeated constants, cycles, and this roots across ESLint and Oxlint", async () => {
    const reviewConfig = JSON.parse(
      readFileSync(resolve(fixtureRoot, ".oxlintrc.review-cases.json"), "utf8"),
    );
    const reviewOptions = reviewConfig.rules[`no-mistakes/${RULE}`][1];
    const valid = lint(
      readFixture("review-cases-valid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", reviewOptions] },
      resolve(fixtureRoot, "review-cases-valid.ts"),
    );
    assert.deepEqual(valid, []);

    const invalid = lint(
      readFixture("review-cases-invalid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", reviewOptions] },
      resolve(fixtureRoot, "review-cases-invalid.ts"),
    );
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/no-fixed-string-catch-report-review-cases.snap");

    const result = spawnSync(
      process.execPath,
      [
        resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
        "--config",
        resolve(fixtureRoot, ".oxlintrc.review-cases.json"),
        "--format",
        "json",
        resolve(fixtureRoot, "review-cases-invalid.ts"),
        resolve(fixtureRoot, "review-cases-valid.ts"),
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.error, undefined, result.stderr);
    const diagnostics = (JSON.parse(result.stdout || "{}").diagnostics || []).filter((d) =>
      d.code?.includes(RULE),
    );
    assert.deepEqual(
      diagnostics.map((d) => [d.labels?.[0]?.span?.line, d.message]),
      invalid.map((m) => [m.line, m.message]),
    );
  });

  it("reports write-only overwrites of the caught error binding across ESLint and Oxlint (#8521)", async () => {
    const valid = lint(
      readFixture("overwritten-valid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
      resolve(fixtureRoot, "overwritten-valid.ts"),
    );
    assert.deepEqual(valid, []);

    const invalid = lint(
      readFixture("overwritten-invalid.ts"),
      { [`no-mistakes/${RULE}`]: ["error", ruleOptions] },
      resolve(fixtureRoot, "overwritten-invalid.ts"),
    );
    assert.ok(invalid.length > 0);
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/no-fixed-string-catch-report-overwritten.snap");

    const oxlint = runOxlint(["overwritten-invalid.ts", "overwritten-valid.ts"]);
    assert.deepEqual(
      oxlint.get("overwritten-valid.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      [],
    );
    assert.deepEqual(
      oxlint.get("overwritten-invalid.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      invalid.map((m) => [m.line, m.message]),
    );
  });
});

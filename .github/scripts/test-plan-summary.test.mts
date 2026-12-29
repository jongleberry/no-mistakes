import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { buildSummary, renderMarkdown } from "./test-plan-summary.mts";

test("a compact plan cannot become a zero-file summary", () => {
  const fixture = new URL("../../test-cases/tests-audit/compact.json", import.meta.url);
  const data = JSON.parse(readFileSync(fixture, "utf8"));
  assert.throws(
    () =>
      buildSummary({
        impacted: {},
        vitest: { data },
        vitestInventory: { status: "ok", files: data.changed_files },
      }),
    /Run the full suite.*--full-suite-threshold off/,
  );
});

test("the impacted checks summary identifies each command's directory", () => {
  const fixture = new URL(
    "../../test-cases/codebase-analysis/vitest-twin-directories/checks.json",
    import.meta.url,
  );
  const data = JSON.parse(readFileSync(fixture, "utf8"));
  const summary = buildSummary({
    impacted: { data, ok: true, timingsMs: {} },
    vitest: { ok: true, timingsMs: {} },
    vitestInventory: { status: "ok", files: [] },
  });
  const markdown = renderMarkdown(summary, {});
  for (const { cwd } of data.checks) {
    assert.ok(markdown.includes(`cwd: \`${cwd}\``));
  }
});

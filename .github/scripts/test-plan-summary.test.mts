import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { buildSummary } from "./test-plan-summary.mts";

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

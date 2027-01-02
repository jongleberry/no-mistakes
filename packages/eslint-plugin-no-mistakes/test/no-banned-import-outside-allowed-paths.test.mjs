import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "vitest";
import { lint, plugin } from "./helpers.mjs";

const id = "no-banned-import-outside-allowed-paths";
const options = {
  checkedPathPatterns: ["backend/**"],
  bannedImports: [{ module: "@acme/rate-limit", names: ["invalidateAll"] }],
};
const filename = "backend/send.mjs";

it("omits tracking only when the configured module cannot occur", () => {
  const sourceCode = {
    text: readFileSync(new URL("./fixtures/lint-rule-cost.ts.txt", import.meta.url), "utf8"),
  };
  const context = { filename, sourceCode, options: [options] };
  assert.deepEqual(plugin.rules[id].create(context), {});
  const code = readFileSync(new URL("./fixtures/escaped-module.mjs.txt", import.meta.url), "utf8");
  const findings = lint(code, { [`no-mistakes/${id}`]: ["error", options] }, filename);
  assert.deepEqual(
    findings.map((finding) => finding.messageId),
    ["bannedImport"],
  );
});

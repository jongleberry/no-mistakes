import { expect, it } from "vitest";
import { require } from "./helpers.mjs";
import { describeOptInForms } from "./plugin-fixture-findings.mjs";

// The schema rejects this first, so reach the validator the way a host without one would.
it("rejects a target with both source forms outside the schema", () => {
  const { validateOptions } = require("../src/rules/restricted-jsx-schema");
  const target = { source: "a", sourcePattern: "a", imported: "A", message: "No." };
  expect(() => validateOptions([{ targets: [target] }])).toThrow("not both");
});

describeOptInForms("restricted-jsx", {
  invalid: [
    [".oxlintrc.pattern.json", "pattern-invalid.tsx"],
    [".oxlintrc.regex.json", "pattern-invalid.tsx"],
  ],
  valid: [
    [".oxlintrc.pattern.json", "pattern-valid.tsx"],
    [".oxlintrc.regex.json", "pattern-valid.tsx"],
  ],
  rejected: [
    [".oxlintrc.both.json"],
    [".oxlintrc.neither.json"],
    [".oxlintrc.bad-pattern.json"],
    [".oxlintrc.element.json"],
  ],
});

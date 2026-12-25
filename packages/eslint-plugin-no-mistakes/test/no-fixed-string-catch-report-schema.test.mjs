import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("no-fixed-string-catch-report", {
  invalid: [[".oxlintrc.arguments.json", "arguments-invalid.ts"]],
  valid: [
    [".oxlintrc.arguments.json", "arguments-valid.ts"],
    [".oxlintrc.scoped.json", "arguments-invalid.ts"],
    [".oxlintrc.default.json", "arguments-valid.ts"],
  ],
  rejected: [[".oxlintrc.bad-type.json"]],
});

import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("test-no-unfailable-assertion", {
  invalid: [[".oxlintrc.json", "repeated-invalid.test.ts"]],
  valid: [[".oxlintrc.json", "repeated-valid.test.ts"]],
  rejected: [],
});

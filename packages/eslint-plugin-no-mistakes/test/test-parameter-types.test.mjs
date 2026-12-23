import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("playwright-no-meta-chord", {
  invalid: [
    [".oxlintrc.json", "pages-invalid.spec.ts"],
    [".oxlintrc.json", "variables-invalid.spec.ts"],
    [".oxlintrc.custom.json", "custom-invalid.spec.ts"],
  ],
  valid: [
    [".oxlintrc.json", "pages-valid.spec.ts"],
    [".oxlintrc.json", "local-type-valid.spec.ts"],
    [".oxlintrc.json", "custom-invalid.spec.ts"],
    [".oxlintrc.json", "forms-valid.spec.ts"],
  ],
  rejected: [],
});

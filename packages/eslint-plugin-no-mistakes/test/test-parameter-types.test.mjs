import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("playwright-no-meta-chord", {
  invalid: [
    [".oxlintrc.custom.json", "helpers-invalid.spec.ts"],
    [".oxlintrc.json", "pages-invalid.spec.ts"],
    [".oxlintrc.json", "variables-invalid.spec.ts"],
    [".oxlintrc.custom.json", "custom-invalid.spec.ts"],
  ],
  valid: [
    [".oxlintrc.custom.json", "helpers-valid.spec.ts"],
    [".oxlintrc.json", "helpers-invalid.spec.ts"],
    [".oxlintrc.json", "pages-valid.spec.ts"],
    [".oxlintrc.json", "local-type-valid.spec.ts"],
    [".oxlintrc.json", "custom-invalid.spec.ts"],
    [".oxlintrc.json", "forms-valid.spec.ts"],
  ],
  rejected: [],
});

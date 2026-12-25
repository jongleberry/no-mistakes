import { describeOptInForms } from "./plugin-fixture-findings.mjs";

const suite = {
  invalid: [
    [".oxlintrc.ambient.json", "ambient-invalid.test.ts"],
    [".oxlintrc.ambient-module-globs.json", "ambient-invalid.test.ts"],
    [".oxlintrc.issue-8586.json", "issue-8586.test.ts"],
  ],
  valid: [
    [".oxlintrc.ambient.json", "ambient-valid.test.ts"],
    [".oxlintrc.ambient-module-globs.json", "ambient-valid.test.ts"],
    [".oxlintrc.module-globs-only.json", "ambient-invalid.test.ts"],
  ],
  rejected: [],
};

describeOptInForms("test-no-typed-enqueue-fake", suite);

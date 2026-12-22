import { describeOptInForms } from "./plugin-fixture-findings.mjs";

const suite = {
  invalid: [
    [".oxlintrc.identifier.json", "identifier-invalid.ts"],
    [".oxlintrc.issue-8587.json", "issue-8587-local.ts"],
    [".oxlintrc.issue-8587.json", "issue-8587-renamed.ts"],
    [".oxlintrc.identifier.json", "identifier-global-invalid.ts"],
    [".oxlintrc.identifier-regex.json", "identifier-regex-invalid.ts"],
    [".oxlintrc.identifier-overlap.json", "identifier-invalid.ts"],
    [".oxlintrc.identifier-overlap.json", "identifier-global-invalid.ts"],
    [".oxlintrc.identifier-other-requirement.json", "identifier-global-invalid.ts"],
    [".oxlintrc.identifier-other-requirement.json", "identifier-invalid.ts"],
    [".oxlintrc.identifier-other-requirement.json", "identifier-other-satisfied.ts"],
  ],
  valid: [
    [".oxlintrc.identifier.json", "identifier-valid.ts"],
    [".oxlintrc.identifier-regex.json", "identifier-regex-valid.ts"],
    [".oxlintrc.identifier-scoped.json", "identifier-invalid.ts"],
  ],
  rejected: [
    ".oxlintrc.identifier-empty.json",
    ".oxlintrc.identifier-mixed.json",
    ".oxlintrc.identifier-bad-pattern.json",
  ],
};

describeOptInForms("require-options-on-imported-call", suite);

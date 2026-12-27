import { describeOptInForms } from "./plugin-fixture-findings.mjs";

const suite = {
  invalid: [
    [".oxlintrc.allow-dynamic.json", "allow-dynamic-invalid.ts"],
    [".oxlintrc.all-imports.json", "all-imports-invalid.ts"],
    [".oxlintrc.issue-8588.json", "issue-8588.ts"],
    [".oxlintrc.all-imports-types.json", "all-imports-invalid.ts"],
    [".oxlintrc.all-imports-types.json", "all-imports-types-invalid.ts"],
    [".oxlintrc.subpaths.json", "subpaths-invalid.ts"],
    [".oxlintrc.all-subpaths.json", "all-subpaths-invalid.ts"],
  ],
  valid: [
    [".oxlintrc.allow-dynamic.json", "allow-dynamic-valid.ts"],
    [".oxlintrc.all-imports.json", "all-imports-valid.ts"],
    [".oxlintrc.all-imports.json", "all-imports-types-invalid.ts"],
    [".oxlintrc.all-imports-types.json", "all-imports-valid.ts"],
    [".oxlintrc.subpaths.json", "subpaths-valid.ts"],
    [".oxlintrc.all-subpaths.json", "all-subpaths-valid.ts"],
  ],
  rejected: [
    ".oxlintrc.fields-without-source.json",
    ".oxlintrc.subpaths-without-source.json",
    ".oxlintrc.non-boolean.json",
  ],
};

describeOptInForms("restricted-api-usage", suite);

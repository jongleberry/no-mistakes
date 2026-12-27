import { describeOptInForms } from "./plugin-fixture-findings.mjs";

const path = ".oxlintrc.path.json";
const forms = ".oxlintrc.path-forms.json";

const suite = {
  invalid: [
    [".oxlintrc.issue-8644-before.json", "lib/things.ts"],
    [".oxlintrc.issue-8644.json", "lib/things.ts"],
    [path, "path-invalid.ts"],
    [path, "path-inferred.ts"],
    [".oxlintrc.inferred.json", "path-inferred.ts"],
    [path, "path-unknown.ts"],
    [path, "path-dynamic-unknown.ts"],
    [forms, "path-forms-invalid.ts"],
    [".oxlintrc.glob-wildcards.json", "path-invalid.ts"],
    [".oxlintrc.no-path.json", "path-valid.ts"],
  ],
  valid: [
    [path, "path-valid.ts"],
    [forms, "path-forms-valid.ts"],
    [".oxlintrc.path-ignore.json", "path-unknown.ts"],
    [".oxlintrc.path-other-file.json", "path-invalid.ts"],
    [".oxlintrc.path-excluded.json", "path-unknown.ts"],
    [".oxlintrc.path-not-included.json", "path-invalid.ts"],
  ],
  rejected: [
    ".oxlintrc.bad-path.json",
    ".oxlintrc.glob-brace.json",
    ".oxlintrc.glob-fragment.json",
    ".oxlintrc.glob-slash.json",
    ".oxlintrc.glob-placeholders.json",
  ],
};

describeOptInForms("server-require-nullable-fetch-wrapper", suite, "nullable-fetch-wrapper-path");

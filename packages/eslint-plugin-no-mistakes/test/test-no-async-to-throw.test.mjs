import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("test-no-async-to-throw", {
  invalid: [
    [".oxlintrc.calls.json", "calls-invalid.test.ts"],
    [".oxlintrc.patterns.json", "patterns-invalid.test.ts"],
  ],
  valid: [
    [".oxlintrc.calls.json", "calls-valid.test.ts"],
    [".oxlintrc.patterns.json", "calls-invalid.test.ts"],
    [".oxlintrc.patterns.json", "patterns-valid.test.ts"],
  ],
  rejected: [
    [".oxlintrc.bad-source.json"],
    [".oxlintrc.bad-name.json"],
    [".oxlintrc.source-only.json"],
    [".oxlintrc.name-only.json"],
    [".oxlintrc.empty-list.json"],
  ],
});

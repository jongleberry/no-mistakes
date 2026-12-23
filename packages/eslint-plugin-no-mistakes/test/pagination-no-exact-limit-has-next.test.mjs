import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("pagination-no-exact-limit-has-next", {
  invalid: [[".oxlintrc.per-name.json", "per-name-invalid.ts"]],
  valid: [
    [".oxlintrc.per-name.json", "per-name-valid.ts"],
    [".oxlintrc.none.json", "per-name-valid.ts"],
  ],
  rejected: [[".oxlintrc.unknown-name.json"], [".oxlintrc.default-names.json"]],
});

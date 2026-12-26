import { describeOptInForms } from "./plugin-fixture-findings.mjs";

describeOptInForms("pagination-no-exact-limit-has-next", {
  invalid: [
    [".oxlintrc.bindings.json", "bindings-invalid.ts"],
    [".oxlintrc.per-name.json", "per-name-invalid.ts"],
  ],
  valid: [
    [".oxlintrc.bindings.json", "bindings-valid.ts"],
    [".oxlintrc.per-name.json", "per-name-valid.ts"],
    [".oxlintrc.none.json", "per-name-valid.ts"],
  ],
  rejected: [[".oxlintrc.unknown-name.json"], [".oxlintrc.default-names.json"]],
});

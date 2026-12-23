import { describeOptInForms } from "./plugin-fixture-findings.mjs";

const family = ".oxlintrc.family.json";
const members = ".oxlintrc.family-members.json";
const computed = ".oxlintrc.computed.json";
const alone = ".oxlintrc.computed-alone.json";
const typeMembers = ".oxlintrc.type-members.json";

const suite = {
  invalid: [
    [".oxlintrc.issue-8644-before.json", "issue-8644.ts"],
    [".oxlintrc.issue-8644.json", "issue-8644.ts"],
    [family, "family-invalid.ts"],
    [members, "family-members-invalid.ts"],
    [computed, "computed-invalid.ts"],
    [computed, "computed-known-invalid.ts"],
    [alone, "computed-invalid.ts"],
    [".oxlintrc.computed-names.json", "computed-members-invalid.ts"],
    [typeMembers, "type-members-invalid.ts"],
    [".oxlintrc.object-keys.json", "type-members-invalid.ts"],
  ],
  valid: [
    [family, "family-valid.ts"],
    [members, "family-members-valid.ts"],
    [computed, "computed-valid.ts"],
    [computed, "computed-shadowed-valid.ts"],
    [computed, "computed-ambient-valid.ts"],
    [computed, "computed-suppressed-valid.ts"],
    [computed, "computed-limits-valid.ts"],
    [alone, "computed-valid.ts"],
    [alone, "computed-known-invalid.ts"],
    [".oxlintrc.literal-only.json", "computed-invalid.ts"],
    [typeMembers, "type-members-valid.ts"],
  ],
  rejected: [
    ".oxlintrc.family-both.json",
    ".oxlintrc.family-without-name.json",
    ".oxlintrc.family-bad-pattern.json",
    ".oxlintrc.type-members-without-pattern.json",
  ],
};

describeOptInForms("restricted-api-usage", suite, "restricted-api-usage-sources");

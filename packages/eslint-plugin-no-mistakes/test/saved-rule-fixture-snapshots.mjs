import { pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

export function savedRuleFixtureSnapshot(rule, options) {
  const cases = [
    ["valid.mjs", undefined],
    ["invalid.mjs", undefined],
    ["custom.mjs", undefined],
    ["custom.mjs", options],
  ];
  return snapshotDocument(
    cases.map(([name, config]) => {
      const path = `${rule}/${name}`;
      const file = `test-cases/eslint-snippets/fixture/${path}`;
      return {
        file,
        options: config ?? null,
        findings: pluginFindings(fixture(path), rule, config, file),
      };
    }),
  );
}

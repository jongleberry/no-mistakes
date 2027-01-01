import { expect, it } from "vitest";
import { fixture, lint, plugin } from "./helpers.mjs";

const form = "react-form-locks-fields-while-saving";
const result = "react-result-message-needs-live-region";
const components = { fieldComponents: ["Input", "Switch"], buttonComponents: ["Button"] };
const classes = {
  resultClasses: ["text-destructive", "text-green-700"],
  alertComponents: ["Alert"],
};

function findings(name, rule, options) {
  const id = "no-mistakes/" + rule;
  const diagnostics = lint(fixture("react-feedback/" + name), { [id]: ["error", options] }, name);
  for (const diagnostic of diagnostics) expect(diagnostic.ruleId).toBe(id);
  return diagnostics.map(({ line, column, message }) => ({ line, column, message }));
}

for (const [name, rule, options, lines] of [
  ["forms.tsx", form, components, [3, 4, 5, 6, 13, 13, 14, 22, 24, 25, 26, 27, 28, 32, 33, 34, 35]],
  ["results.tsx", result, classes, [2, 3, 4, 18, 19, 22, 26]],
]) {
  it(rule, async () => {
    for (const preset of Object.values(plugin.configs)) {
      expect(preset.rules["no-mistakes/" + rule]).toBeUndefined();
    }
    const hits = findings(name, rule, options);
    expect(hits.map((hit) => hit.line)).toEqual(lines);
    await expect(JSON.stringify(hits, null, 2)).toMatchFileSnapshot("snapshots/" + rule + ".snap");
  });
}

it("replaces request words and requires explicit component names", () => {
  expect(findings("forms.tsx", form, { busyWords: ["posting"] }).map((hit) => hit.line)).toEqual([
    23,
  ]);
});

it("requires result classes", () => {
  expect(findings("results.tsx", result, {})).toEqual([]);
});

it("recognizes qualified components and a loading button inside a locked fieldset", () => {
  const options = { fieldComponents: ["UI.Input"], buttonComponents: ["UI.Button"], busyWords: [] };
  expect(findings("forms.tsx", form, options).map((hit) => hit.line)).toEqual([31]);
});

it("follows announcements and conditions through rendered expressions", () => {
  expect(findings("wrappers.tsx", result, classes).map((hit) => hit.line)).toEqual([
    9, 10, 11, 12, 13,
  ]);
});

it("ignores literal false locks while respecting other locks and spreads", () => {
  expect(findings("locks.tsx", form, components).map((hit) => hit.line)).toEqual([2, 3, 4]);
});

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { __dirname, plugin } from "./helpers.mjs";
import { pluginFindings } from "./diagnostic-snapshot.mjs";
const id = "react-no-stale-row-close";

const cases = [
  ["try-after", 1],
  ["finally", 1],
  ["finalizer-await", 1],
  ["member", 1],
  ["object", 1],
  ["array", 1],
  ["template", 1],
  ["construct", 1],
  ["ternary", 1],
  ["switch", 2],
  ["and-test", 1],
  ["or-test", 1],
  ["optional-base", 1],
  ["spread", 1],
  ["sequence", 1],
  ["conditional-try", 0],
  ["catch-only", 0],
  ["conditional-values", 0],
  ["conditional-key", 0],
  ["conditional-argument", 0],
  ["conditional-switch", 0],
  ["mixed-test", 0],
  ["nullish-test", 0],
  ["optional", 0],
  ["after-test", 1],
  ["plain-block", 1],
  ["wrapped", 1],
  ["deferred", 0],
  ["callback", 0],
  ["inner", 0],
  ["maybe", 0],
  ["assign", 1],
  ["left", 1],
  ["guard-else", 1],
  ["simple", 1],
  ["guard", 1],
  ["attempt", 1],
  ["outer", 1],
  ["result", 1],
  ["negative", 1],
  ["updater", 0],
  ["before", 0],
  ["cancel", 0],
  ["sibling", 0],
  ["nested", 0],
  ["branch", 0],
  ["shadow", 0],
  ["conditional", 0],
  ["value", 0],
  ["suppressed", 0],
  ["foreign", 0],
  ["namespace", 1],
  ["default", 1],
  ["fake", 0],
  ["first", 0],
  ["unconfigured", 0, {}],
  ["different", 0],
];
it("is opt-in", () => {
  expect(plugin.rules[id]).toBeDefined();
  for (const config of Object.values(plugin.configs))
    expect(config.rules["no-mistakes/" + id]).toBeUndefined();
});
it("checks saved examples", async () => {
  const results = {};
  for (const [name, count, settings = { setters: ["^setAct.*$"] }] of cases) {
    const code = readFileSync(
      resolve(
        __dirname,
        "../../../test-cases/eslint-snippets/fixture/react-no-stale-row-close",
        name + ".js",
      ),
      "utf8",
    );
    const findings = pluginFindings(code, id, settings, "grid.js");
    expect.soft(findings, name).toHaveLength(count);
    results[name] = findings;
  }
  await expect(JSON.stringify(results, null, 2) + "\n").toMatchFileSnapshot(
    "snapshots/" + id + ".snap",
  );
});

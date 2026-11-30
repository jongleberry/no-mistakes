import { externalExclusions } from "./external-exclusions.mjs";

import defaultExclusions, { fixtureExclusions } from "./fixture-exclusions.mjs";
var exclusions = ["**/node_modules/**", "**/.git/**"];

export const configs = [
  { test: { exclude: [...exclusions] } },
  [{ test: { exclude: [...exclusions] } }, { test: { exclude: [...exclusions, ...externalExclusions] } }],
  { test: { exclude: [...exclusions, ...fixtureExclusions] } },
  { test: { exclude: ["**/node_modules/**", "**/.git/**"] } },
  { test: { exclude: [...defaultExclusions] } },
  { test: { exclude: [...unresolvedGlobal] } },
  { test: { exclude: [...[, "tmp/**"]] } },
];

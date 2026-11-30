import { fixtureExclusions } from "./fixture-exclusions.mjs";
import { missing } from "./missing-exclusions.mjs";
var exclusions = ["**/node_modules/**", "**/.git/**"];

export const configs = [
  { test: { exclude: [...exclusions] } },
  { test: { exclude: [...exclusions, ...fixtureExclusions] } },
  { test: { exclude: [...exclusions, ...missing] } },
  { test: { exclude: [...exclusions, ...runtimeExclusions()] } },
];

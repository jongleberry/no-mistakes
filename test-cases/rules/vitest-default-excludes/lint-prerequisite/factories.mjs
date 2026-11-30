import { externalExclusions } from "./external-exclusions.mjs";

var exclusions = ["**/node_modules/**", "**/.git/**"];

export const configs = [
  { test: { exclude: [...exclusions] } },
  [{ test: { exclude: [...exclusions] } }, { test: { exclude: [...exclusions, ...externalExclusions] } }],
];

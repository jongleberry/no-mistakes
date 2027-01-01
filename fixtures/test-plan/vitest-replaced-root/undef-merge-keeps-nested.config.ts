import { mergeConfig } from "vitest/config";
export default mergeConfig(
  { root: "./web", test: { root: "./apps", projects: ["./a"] } },
  { test: { root: undefined } },
);

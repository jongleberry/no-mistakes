import { mergeConfig } from "vitest/config";
export default mergeConfig(
  { test: { root: "./apps", projects: ["./a"] } },
  { root: "./web" },
);

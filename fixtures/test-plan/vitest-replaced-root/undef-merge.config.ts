import { mergeConfig } from "vitest/config";
export default mergeConfig(
  { test: { root: undefined, projects: ["./a"] } },
  { root: "./web" },
);

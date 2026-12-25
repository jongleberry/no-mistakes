import { defineConfig, mergeConfig } from "vitest/config";
import { shared } from "../src/base";

export default mergeConfig(
  shared,
  defineConfig({
    test: { retry: 2, projects: [{ test: { name: "unit", retry: 3 } }] },
  }),
);

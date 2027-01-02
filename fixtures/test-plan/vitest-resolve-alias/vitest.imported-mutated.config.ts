import { defineConfig } from "vitest/config";
import { mutatedAliases } from "./shared-mutated-aliases";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: mutatedAliases,
        },
        test: {
          name: "aliased",
          include: ["aliased/**/*.test.ts"],
        },
      },
      {
        test: {
          name: "unit",
          include: ["unit/**/*.test.ts"],
        },
      },
    ],
  },
});

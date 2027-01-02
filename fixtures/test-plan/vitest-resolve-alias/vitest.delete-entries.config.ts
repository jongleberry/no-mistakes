import { defineConfig } from "vitest/config";
import { entries } from "./delete";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: entries,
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

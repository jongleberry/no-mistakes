import { defineConfig } from "vitest/config";
import { spread } from "./delete";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: spread,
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

import { defineConfig } from "vitest/config";
import { sharedAliases } from "./shared-aliases";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            ...sharedAliases,
          ],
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

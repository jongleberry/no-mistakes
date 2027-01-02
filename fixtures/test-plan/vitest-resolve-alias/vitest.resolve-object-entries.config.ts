import { defineConfig } from "vitest/config";
import { sharedAliases } from "./shared-aliases";

const computed = "dynamic";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: {
            [computed]: "./mocks/card-stub.tsx",
            bad() {},
            ...sharedAliases,
          },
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

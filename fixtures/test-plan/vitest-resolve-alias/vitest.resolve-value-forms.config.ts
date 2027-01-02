import { defineConfig } from "vitest/config";

declare function makeResolve(): Record<string, unknown>;

export default defineConfig({
  test: {
    projects: [
      {
        resolve: makeResolve(),
        test: {
          name: "aliased",
          include: ["aliased/**/*.test.ts"],
        },
      },
      {
        resolve: [] as unknown as Record<string, unknown>,
        test: {
          name: "bad",
          include: ["aliased/**/*.test.ts"],
        },
      },
      {
        resolve: undefined,
        test: {
          name: "unit",
          include: ["unit/**/*.test.ts"],
        },
      },
    ],
  },
});

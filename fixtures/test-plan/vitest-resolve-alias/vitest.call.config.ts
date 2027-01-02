import path from "node:path";
import { defineConfig } from "vitest/config";

function buildAliases() {
  return [{ find: "@/card", replacement: path.resolve(__dirname, "./mocks/card-stub.tsx") }];
}

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: buildAliases(),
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

import path from "node:path";
import { defineConfig } from "vitest/config";

const baseAliases = [
  { find: "@/banner", replacement: path.resolve(__dirname, "./mocks/banner-stub.tsx") },
];
baseAliases.push({ find: "@/card", replacement: path.resolve(__dirname, "./mocks/card-stub.tsx") });

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [...baseAliases],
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

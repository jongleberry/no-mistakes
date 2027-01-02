import path from "node:path";
import { defineConfig } from "vitest/config";

function buildAliases() {
  return [{ find: "@/geometry", replacement: path.resolve(__dirname, "./mocks/geometry.wasm") }];
}

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: buildAliases(),
        },
        test: {
          name: "assets",
          include: ["assets/**/*.test.ts"],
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

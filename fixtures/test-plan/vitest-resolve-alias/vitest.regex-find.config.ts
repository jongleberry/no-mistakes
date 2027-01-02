import path from "node:path";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            {
              find: /^@\/card$/i,
              replacement: path.resolve(__dirname, "./mocks/card-stub.tsx"),
            },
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

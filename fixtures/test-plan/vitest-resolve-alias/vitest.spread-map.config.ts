import path from "node:path";
import { defineConfig } from "vitest/config";

const names = ["card", "banner"];

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            ...names.map((name) => ({
              find: `@/${name}`,
              replacement: path.resolve(__dirname, `./mocks/${name}-stub.tsx`),
            })),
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

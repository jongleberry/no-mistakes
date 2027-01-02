import { resolve } from "node:path";
import { defineConfig } from "vitest/config";
import { webAlias } from "./shared-web-alias";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            { find: "@/card", replacement: resolve(process.cwd(), "mocks/card-stub.tsx") },
            ...Object.entries(webAlias).map(([find, replacement]) => ({ find, replacement })),
          ],
        },
        test: {
          name: "ordered",
          include: ["ordered/**/*.test.ts"],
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

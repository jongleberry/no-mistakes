import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

const baseAliases = [
  {
    find: "@/card",
    replacement: fileURLToPath(new URL("./mocks/card-stub.tsx", import.meta.url)),
  },
  {
    find: "@/banner",
    replacement: path.resolve(__dirname, "./mocks/banner-stub.tsx"),
  },
] as const;

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            ...baseAliases,
            {
              find: "@lib/",
              replacement: path.resolve(__dirname, "./mocks/lib/"),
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

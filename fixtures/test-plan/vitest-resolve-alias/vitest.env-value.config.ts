import { resolve } from "node:path";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            { find: "@/card", replacement: process.env.CARD_MOCK ?? "./mocks/card-stub.tsx" },
            { find: "@/banner", replacement: resolve(process.cwd(), process.env.CARD_DIR ?? "mocks") },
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

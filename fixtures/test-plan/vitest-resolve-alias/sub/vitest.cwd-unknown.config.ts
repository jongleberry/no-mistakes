import { resolve } from "node:path";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: {
            "@": resolve(process.cwd(), "web"),
          },
        },
        test: {
          name: "ordered",
          include: ["../ordered/**/*.test.ts"],
        },
      },
    ],
  },
});

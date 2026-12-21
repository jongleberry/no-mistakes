import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: "alpha",
          include: ["apps/alpha/src/alpha.test.ts"],
        },
      },
      {
        test: {
          name: "beta",
          include: ["apps/beta/src/beta.test.ts"],
        },
      },
    ],
  },
});

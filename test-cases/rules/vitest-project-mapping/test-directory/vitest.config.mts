import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [
      { name: "unit-a", include: ["lib/__tests__/a.test.ts", "lib/__tests__/shared.ts"] },
      { name: "unit-b", include: ["lib/__tests__/shared.ts"] },
    ],
  },
});

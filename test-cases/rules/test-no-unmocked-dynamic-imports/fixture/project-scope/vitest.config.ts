import { defineConfig } from "vitest/config";

export default defineConfig({
  test: { include: ["**/*.check.ts"], exclude: ["web/src/skipped.test.ts", "web/e2e/**"] },
});

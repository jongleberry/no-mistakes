import { defineConfig } from "vitest/config";

export default defineConfig({
  test: { projects: process.env.CI ? [{ test: { name: "unit", retry: 3 } }] : [] },
});

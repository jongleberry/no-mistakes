import { defineConfig } from "@playwright/test";
export default defineConfig({ testDir: "e2e", testIgnore: "**/ignored.spec.ts" });

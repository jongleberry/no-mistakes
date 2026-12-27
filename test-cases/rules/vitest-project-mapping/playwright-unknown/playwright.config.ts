import { defineConfig } from "@playwright/test";
export default defineConfig({ testDir: process.env.SPEC_DIR });

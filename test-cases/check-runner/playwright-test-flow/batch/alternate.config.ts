import { defineConfig } from "@playwright/test";
export default defineConfig({ projects: [{ name: "browser", testDir: "./other" }] });

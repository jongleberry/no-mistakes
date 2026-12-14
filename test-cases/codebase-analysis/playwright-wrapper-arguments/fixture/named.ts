import { defineConfig } from "playwright/test";
export default (defineConfig)({ projects: [{ testDir: "browser" }] }, { testDir: "desktop" });

import { defineConfig as configure } from "@playwright/test";
export default configure({ projects: [{ testDir: "browser" }] }, { testDir: "desktop" });

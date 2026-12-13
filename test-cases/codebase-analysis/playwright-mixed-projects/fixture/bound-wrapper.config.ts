import { defineConfig } from "@playwright/test";

const base = defineConfig({ projects: [{ testDir: "desktop" }] });
export default { projects: [{ testDir: "browser" }], ...base };

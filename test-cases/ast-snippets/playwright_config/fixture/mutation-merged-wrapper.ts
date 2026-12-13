import { defineConfig as configure } from "@playwright/test";
const base = { projects: [{ testDir: "browser" }] };
export default configure(base, { projects: [{ testDir: "desktop" }] });

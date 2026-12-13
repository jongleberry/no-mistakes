import * as playwright from "@playwright/test";

const base = playwright.defineConfig({ projects: [{ testDir: "desktop" }] });
export default { projects: [{ testDir: "browser" }], ...base };

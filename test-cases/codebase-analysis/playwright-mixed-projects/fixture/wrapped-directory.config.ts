import { defineConfig } from "@playwright/test";
const shared = defineConfig({ testDir: "browser" });
export default { ...shared, projects: [{ name: "chrome" }] };

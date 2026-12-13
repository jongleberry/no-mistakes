import { defineConfig } from "@playwright/test";

export default { ...defineConfig({ testDir: "browser", projects: [{ name: "web" }] }) };

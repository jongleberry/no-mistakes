module.exports = require("@playwright/test").defineConfig({ projects: [{ testDir: "browser" }] }, { testDir: "desktop" });

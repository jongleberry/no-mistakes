const runner = require("@playwright/test");
module.exports = runner.defineConfig({ projects: [{ testDir: "browser" }] }, { testDir: "desktop" });

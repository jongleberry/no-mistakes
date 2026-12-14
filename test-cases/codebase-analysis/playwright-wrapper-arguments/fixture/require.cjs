const { defineConfig: configure } = require("playwright/test");
module.exports = configure({ projects: [{ testDir: "browser" }] }, { testDir: "desktop" });

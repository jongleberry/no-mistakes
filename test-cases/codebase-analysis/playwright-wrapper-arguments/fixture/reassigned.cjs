let { defineConfig } = require("@playwright/test");
defineConfig = (options, mode) => mode === "local" ? options : {};
module.exports = defineConfig({ projects: [{ testDir: "browser" }] }, "local");

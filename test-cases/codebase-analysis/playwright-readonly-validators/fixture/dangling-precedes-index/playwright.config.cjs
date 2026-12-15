const { defineConfig } = require("@playwright/test");
const { checkTimeouts } = require("./validators");

const config = defineConfig({
  testDir: "./e2e",
  projects: [{ name: "chromium" }],
});
checkTimeouts(config);
module.exports = config;

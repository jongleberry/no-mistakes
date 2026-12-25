const playwright = require("@playwright/test");

module.exports = playwright.defineConfig({ retries: 2 });

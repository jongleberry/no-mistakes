const { defineConfig, devices } = require("@playwright/test");
const playwright = require("@playwright/test");
const { devices: ownDevices } = require("./own-devices");

module.exports = defineConfig({
  testDir: "./e2e",
  use: { baseURL: "http://localhost:3000", testIdAttribute: "data-cy" },
  projects: [
    { name: "destructured", use: { ...devices["Desktop Chrome"] } },
    { name: "namespace", use: { ...playwright.devices["Desktop Chrome"] } },
    { name: "own-devices", use: { ...ownDevices["Kiosk"] } },
  ],
});

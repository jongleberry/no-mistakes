const shared = require("./shared-jest.cjs");

module.exports = {
  testEnvironmentOptions: { customExportConditions: ["browser"] },
  projects: [
    {
      ...shared,
      displayName: "browser",
      testMatch: ["**/browser.test.js"],
    },
    {
      displayName: "server",
      testEnvironmentOptions: { customExportConditions: ["server"] },
      testMatch: ["**/server.test.js"],
    },
    {
      displayName: "empty",
      testEnvironmentOptions: { customExportConditions: [] },
      testMatch: ["**/empty.test.js"],
    },
    {
      displayName: "node-default",
      testEnvironment: "node",
      testMatch: ["**/node-default.test.js"],
    },
    {
      displayName: "implicit-default",
      testMatch: ["**/implicit-default.test.js"],
    },
    {
      displayName: "dom-default",
      testEnvironment: "jsdom",
      testMatch: ["**/dom-default.test.js"],
    },
  ],
};

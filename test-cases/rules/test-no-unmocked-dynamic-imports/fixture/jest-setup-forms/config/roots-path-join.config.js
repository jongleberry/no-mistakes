const path = require("node:path");

module.exports = {
  roots: [path.join(__dirname, "../web")],
  testMatch: ["**/*.check.ts"],
  setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
};

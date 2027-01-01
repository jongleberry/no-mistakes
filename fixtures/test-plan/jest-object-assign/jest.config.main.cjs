const baseConfig = require("./jest.config.base.cjs");

module.exports = Object.assign({}, baseConfig, {
  roots: ["<rootDir>/src"],
  setupFiles: ["<rootDir>/setup/env.js"],
  setupFilesAfterEnv: ["<rootDir>/setup/after.js"],
});

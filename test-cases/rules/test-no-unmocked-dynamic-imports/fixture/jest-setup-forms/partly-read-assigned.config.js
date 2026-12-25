const config = { ...require("./other.base") };
config.testMatch = ["**/*.check.ts"];
config.setupFilesAfterEnv = ["<rootDir>/jest.setup.js"];

module.exports = config;

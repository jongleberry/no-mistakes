const config = merge({ testEnvironment: "node" }, { clearMocks: true });
config.testMatch = ["**/*.check.js"];

module.exports = config;

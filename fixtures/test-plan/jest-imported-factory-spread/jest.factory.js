function makeConfig(overrides) {
  return {
    testMatch: ["<rootDir>/src/**/*.test.js"],
    setupFilesAfterEnv: ["<rootDir>/setup/base.js"],
    ...overrides,
  };
}
module.exports = { makeConfig };

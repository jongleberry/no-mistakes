function makeConfig(overrides) {
  const extra = process.env.CI ? ["./ci.js"] : [];
  return {
    testMatch: ["<rootDir>/src/**/*.test.js"],
    setupFiles: extra,
    ...overrides,
  };
}
module.exports = { makeConfig };

module.exports = (
  o = { setupFilesAfterEnv: ["<rootDir>/setup/after.js"] },
) => ({
  testMatch: ["<rootDir>/src/**/*.test.js"],
  setupFiles: ["<rootDir>/setup/env.js"],
  ...o,
});

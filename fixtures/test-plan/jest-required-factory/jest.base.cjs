module.exports = (options) =>
  Object.assign(
    {
      testMatch: ["<rootDir>/src/**/*.test.js"],
      setupFiles: ["<rootDir>/setup/env.js"],
    },
    options,
  );

module.exports = {
  testMatch: ["**/*.test.js"],
  testEnvironmentOptions: {
    customExportConditions: process.env.JEST_CONDITIONS.split(","),
  },
};

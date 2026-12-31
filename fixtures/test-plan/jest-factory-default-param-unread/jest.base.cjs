module.exports = (o = getDefaults()) => ({
  testMatch: ["<rootDir>/src/**/*.test.js"],
  ...o,
});

module.exports = {
  testMatch: [
    "**/*.test.js",
    "!**/test-fixtures/**",
    process.env.EXTRA_TEST_MATCH,
  ],
};

const base = ["**/*.test.js"];
module.exports = {
  testMatch: [...base, "!**/test-fixtures/**", ...base],
};

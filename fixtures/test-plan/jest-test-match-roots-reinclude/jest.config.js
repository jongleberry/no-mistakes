module.exports = {
  roots: ["<rootDir>/src"],
  testMatch: ["**/*.test.js", "!**/sub/**", "**/src/sub/keep.test.js"],
};

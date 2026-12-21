const shared = ["**/*.contract.js"];
const ignored = ["/omit/"];
module.exports = () => ({
  displayName: "app",
  testMatch: [...shared, "**/*.integration.js"],
  testPathIgnorePatterns: [...ignored, "/ignore/"],
  moduleNameMapper: {
    "^theme$": ["<rootDir>/../shared/local.js", "<rootDir>/../shared/default.js"],
  },
});

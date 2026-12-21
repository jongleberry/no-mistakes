module.exports = {
  testRegex: [/.*(?!\.integration)\.test\.js$/, "("],
  testPathIgnorePatterns: ["/(?!keep)skip", "["],
  setupFilesAfterEnv: ["./after.js"],
  globalTeardown: "./down.js",
  moduleNameMapper: { "(": "./invalid.js" },
};

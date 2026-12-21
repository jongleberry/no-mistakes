module.exports = {
  displayName: { name: "beta", color: "blue" },
  testMatch: ["**/*.test.ts"],
  testPathIgnorePatterns: ["/e2e/"],
  setupFilesAfterEnv: ["./setup/beta-setup.ts"],
  moduleNameMapper: {
    "^@beta-alias/(.*)$": "<rootDir>/lib/$1",
  },
};

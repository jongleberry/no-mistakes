const config = Object.assign({}, {
  moduleNameMapper: {
    "^@shared/(.*)$": "<rootDir>/src/$1",
  },
  testMatch: ["<rootDir>/src/**/*.test.js"],
});
config.setupFilesAfterEnv = ["<rootDir>/setup/after.js"];
module.exports = config;

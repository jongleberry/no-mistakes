const patterns = process.env.TEST_PATTERNS.split(",");

module.exports = { testMatch: patterns, setupFilesAfterEnv: ["<rootDir>/setup.js"] };

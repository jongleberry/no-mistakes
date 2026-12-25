const patterns = ["<rootDir>/src/**/*.check.ts"];

module.exports = { testMatch: patterns, setupFilesAfterEnv: ["<rootDir>/setup.js"] };

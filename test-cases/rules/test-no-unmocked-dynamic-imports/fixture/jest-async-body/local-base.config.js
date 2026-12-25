const base = { testMatch: ["**/*.test.ts"] };

module.exports = mergeConfig(base, { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] });

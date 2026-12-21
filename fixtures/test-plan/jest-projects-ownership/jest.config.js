module.exports = {
  globalSetup: "<rootDir>/shared/global-setup.ts",
  globalTeardown: "<rootDir>/shared/global-teardown.ts",
  testTimeout: 15000,
  projects: [
    {
      displayName: "alpha",
      rootDir: "packages/alpha",
      roots: ["<rootDir>/src"],
      testMatch: ["**/*.test.ts"],
      testPathIgnorePatterns: [
        "/node_modules/",
        "/sample-fixtures/",
        "<rootDir>/src/ignored/",
      ],
      setupFiles: ["<rootDir>/setup/env.ts"],
      setupFilesAfterEnv: ["<rootDir>/setup/after-env.ts"],
      moduleNameMapper: {
        "^@alpha-alias/(.*)$": "<rootDir>/src/aliased/$1",
      },
      testTimeout: 25000,
    },
    "<rootDir>/packages/beta",
    "<rootDir>/packages/gamma/package.json",
  ],
};

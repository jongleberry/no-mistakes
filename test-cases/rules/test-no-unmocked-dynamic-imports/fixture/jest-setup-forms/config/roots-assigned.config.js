const config = { testMatch: ["**/*.check.ts"], setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"] };
config.roots = ["<rootDir>/../web"];

module.exports = config;

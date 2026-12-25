const config = {};
config.projects = [{ testMatch: ["**/*.check.ts"], setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"] }];

module.exports = config;

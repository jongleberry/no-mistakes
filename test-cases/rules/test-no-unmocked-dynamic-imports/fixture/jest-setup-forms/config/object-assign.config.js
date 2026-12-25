const config = {};
Object.assign(config, { testMatch: ["**/*.check.ts"], setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"] });

module.exports = config;

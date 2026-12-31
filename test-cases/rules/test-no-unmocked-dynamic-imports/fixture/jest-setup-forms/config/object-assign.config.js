const config = {};
Object.assign(config, {
  roots: ["<rootDir>/../web"],
  testMatch: ["**/*.check.ts"],
  setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
});

module.exports = config;

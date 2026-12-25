module.exports = {
  ...sharedConfig(),
  roots: ["<rootDir>/../web"],
  testMatch: ["**/*.check.ts"],
  setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
};

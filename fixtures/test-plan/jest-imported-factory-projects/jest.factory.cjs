exports.makeProject = (overrides) => ({
  setupFilesAfterEnv: ["<rootDir>/../../setup/shared.js"],
  ...overrides,
});

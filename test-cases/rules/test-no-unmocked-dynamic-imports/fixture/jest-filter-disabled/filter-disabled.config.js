const isCi = Boolean(process.env.CI);

module.exports = {
  // no-mistakes-disable-next-line test-no-unmocked-dynamic-imports
  setupFilesAfterEnv: [isCi && "<rootDir>/extra/setup.js", "<rootDir>/jest.setup.js"].filter(Boolean),
};

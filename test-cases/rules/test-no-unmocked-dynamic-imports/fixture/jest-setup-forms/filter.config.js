const isCi = Boolean(process.env.CI);

module.exports = {
  setupFilesAfterEnv: [isCi && "<rootDir>/extra/setup.js", "<rootDir>/jest.setup.js"].filter(Boolean),
};

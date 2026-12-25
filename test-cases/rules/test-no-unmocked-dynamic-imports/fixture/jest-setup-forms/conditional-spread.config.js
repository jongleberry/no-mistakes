const isCi = Boolean(process.env.CI);

module.exports = {
  setupFilesAfterEnv: ["<rootDir>/jest.setup.js", ...(isCi ? ["<rootDir>/extra/setup.js"] : [])],
};

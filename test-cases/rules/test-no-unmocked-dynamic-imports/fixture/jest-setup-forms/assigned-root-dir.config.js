const config = { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
config.rootDir = process.env.JEST_ROOT;

module.exports = config;

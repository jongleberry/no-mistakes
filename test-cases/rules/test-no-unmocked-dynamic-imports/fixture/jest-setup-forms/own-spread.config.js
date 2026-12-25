const config = { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
config.setupFilesAfterEnv = [...config.setupFilesAfterEnv, "<rootDir>/extra/setup.js"];

module.exports = config;

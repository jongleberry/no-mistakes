const common = { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

module.exports = { setupFilesAfterEnv: [...common.setupFilesAfterEnv, "<rootDir>/extra/setup.js"] };

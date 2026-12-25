const shared = ["<rootDir>/jest.setup.js"];

module.exports = { setupFilesAfterEnv: [...shared, "<rootDir>/extra/setup.js"] };

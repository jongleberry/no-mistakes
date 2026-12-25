const config = { rootDir: "..", setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
if (process.env.JEST_ROOT) config.rootDir = process.env.JEST_ROOT;

module.exports = config;

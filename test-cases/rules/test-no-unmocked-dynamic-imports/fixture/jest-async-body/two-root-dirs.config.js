const web = { rootDir: "web", setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
const api = { rootDir: "api", setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

module.exports = pick(web, api);

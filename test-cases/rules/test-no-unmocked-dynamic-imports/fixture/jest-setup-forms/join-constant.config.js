const path = require("node:path");
const root = ".";

module.exports = { rootDir: path.join(__dirname, root), setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

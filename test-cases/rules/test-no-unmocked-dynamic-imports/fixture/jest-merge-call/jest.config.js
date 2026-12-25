const { mergeConfig } = require("./tools/merge");
const base = require("./tools/jest.base");

module.exports = mergeConfig(base, { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] });

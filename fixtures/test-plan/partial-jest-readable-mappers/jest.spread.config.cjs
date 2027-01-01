const { pathsToModuleNameMapper } = require("ts-jest");
const { compilerOptions } = require("./config/tsconfig.json");
module.exports = { moduleNameMapper: { "^literal$": "<rootDir>/src/m2.js", ...pathsToModuleNameMapper(compilerOptions.paths, { prefix: "<rootDir>/src/" }) } };

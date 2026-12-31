const { pathsToModuleNameMapper } = require("ts-jest");
const { compilerOptions } = require("./config/tsconfig.json");
module.exports = {
  moduleNameMapper: {
    ...pathsToModuleNameMapper(compilerOptions.paths, { prefix: "<rootDir>/src/" }),
    "^@app/(.*)$": "<rootDir>/src/new/$1",
  },
};

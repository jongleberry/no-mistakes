const { makeProject } = require("./jest.factory.cjs");
module.exports = {
  projects: [
    makeProject({
      displayName: "a",
      rootDir: "<rootDir>/packages/a",
      setupFiles: ["<rootDir>/setup.js"],
    }),
    makeProject({
      displayName: "b",
      rootDir: "<rootDir>/packages/b",
      setupFiles: ["<rootDir>/setup.js"],
    }),
  ],
};

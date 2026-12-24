// Both entries name this config: it is one project, with its `globalSetup` once.
module.exports = {
  displayName: "root",
  globalSetup: "./setup.js",
  testTimeout: 10000,
  projects: [".", "<rootDir>"],
};

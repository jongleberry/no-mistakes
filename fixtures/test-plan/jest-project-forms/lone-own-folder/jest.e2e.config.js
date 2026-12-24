// Jest reads this file, not the folder's other config, for its own folder as the only project.
module.exports = {
  projects: ["<rootDir>"],
  testMatch: ["<rootDir>/e2e/**/*.e2e.js"],
};

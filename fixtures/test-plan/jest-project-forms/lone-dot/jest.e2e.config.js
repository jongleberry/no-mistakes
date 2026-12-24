// Jest reads the folder's config for ".", which here is the bare package.json.
module.exports = {
  projects: ["."],
  testMatch: ["<rootDir>/e2e/**/*.e2e.js"],
};

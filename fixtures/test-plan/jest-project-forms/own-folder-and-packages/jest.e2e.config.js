// With more than one entry, Jest reads the folder's own config for `<rootDir>`.
module.exports = {
  projects: ["<rootDir>", "<rootDir>/packages/*"],
  testMatch: ["<rootDir>/e2e/**/*.e2e.js"],
};

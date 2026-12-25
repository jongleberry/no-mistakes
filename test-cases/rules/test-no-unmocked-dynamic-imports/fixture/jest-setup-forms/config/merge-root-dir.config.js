const base = {
  testMatch: ["<rootDir>/web/**/*.check.ts"],
  setupFilesAfterEnv: ["<rootDir>/jest.setup.js"],
};
module.exports = mergeConfig(base, { rootDir: ".." });

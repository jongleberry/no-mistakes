const base = {
  testMatch: ["<rootDir>/web/**/*.check.ts"],
  setupFilesAfterEnv: ["<rootDir>/jest.setup.js"],
};
Object.assign(base, { rootDir: ".." });
module.exports = base;

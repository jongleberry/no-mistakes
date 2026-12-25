const config = { rootDir: ".." };
Object.assign(config, {
  testMatch: ["<rootDir>/web/**/*.check.ts"],
  setupFilesAfterEnv: ["<rootDir>/jest.setup.js"],
});
module.exports = config;

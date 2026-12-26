const common = { rootDir: ".." };
module.exports = {
  projects: [
    {
      ...common,
      testMatch: ["<rootDir>/web/**/*.check.ts"],
      setupFilesAfterEnv: ["<rootDir>/jest.setup.js"],
    },
    require("./other"),
  ],
};

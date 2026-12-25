module.exports = {
  projects: [
    {
      testMatch: ["<rootDir>/../web/**/*.check.ts"],
      setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
    },
    { rootDir: "<rootDir>/e2e" },
    require("./other"),
  ],
};

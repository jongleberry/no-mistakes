const common = { testEnvironment: "node" };
module.exports = {
  projects: [
    {
      ...common,
      testMatch: ["<rootDir>/../web/**/*.check.ts"],
      setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
    },
    { ...common, rootDir: "<rootDir>/e2e" },
    require("./other"),
  ],
};

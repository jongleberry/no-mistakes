module.exports = async () => ({
  projects: [
    {
      rootDir: "<rootDir>/../web",
      testMatch: ["<rootDir>/**/*.check.ts"],
      setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
    },
    await otherProject(),
  ],
});

function createConfig() {
  return { setupFilesAfterEnv: ["<rootDir>/test/setup.ts"] };
}
export default () => ({
  ...createConfig({}),
  testMatch: ["<rootDir>/known/**/*.test.js"],
});

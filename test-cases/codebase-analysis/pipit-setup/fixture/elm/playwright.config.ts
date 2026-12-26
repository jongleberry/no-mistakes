export default {
  name: "elm",
  testDir: "e2e",
  testMatch: "**/*.spec.ts",
  globalSetup: "./start.ts",
  globalTeardown: "./finish.ts",
};

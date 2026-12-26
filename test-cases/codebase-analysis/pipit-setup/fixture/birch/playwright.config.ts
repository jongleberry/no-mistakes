export default {
  name: "birch",
  testDir: "e2e",
  testMatch: process.env.PIPIT_MATCH,
  globalSetup: "./start.ts",
  globalTeardown: "./finish.ts",
};

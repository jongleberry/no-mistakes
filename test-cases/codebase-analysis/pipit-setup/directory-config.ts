export default {
  projects: [{
    testDir: "e2e",
    ...JSON.parse("{}"),
    name: "birch",
    testMatch: "**/birch/e2e/wing.spec.ts",
  }],
  globalSetup: "./start.ts",
};

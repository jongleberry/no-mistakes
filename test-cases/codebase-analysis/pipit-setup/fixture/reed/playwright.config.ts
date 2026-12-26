export default {
  name: "reed",
  projects: [{
    testDir: "e2e",
    ...JSON.parse("{}"),
    name: "reed",
    testMatch: "**/reed.spec.ts",
  }],
};

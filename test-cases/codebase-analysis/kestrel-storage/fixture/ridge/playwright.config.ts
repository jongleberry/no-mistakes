export default {
  projects: [{
    testDir: "e2e",
    ...JSON.parse("{}"),
    name: "ridge",
    testMatch: "**/ridge.spec.ts",
    use: { storageState: "ridge.json" },
  }],
};

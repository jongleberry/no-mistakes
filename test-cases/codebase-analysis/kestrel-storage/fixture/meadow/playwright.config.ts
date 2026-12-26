export default {
  use: { storageState: "meadow/root.json" },
  ...JSON.parse("{}"),
  name: "meadow",
  testDir: "e2e",
  testMatch: "**/root.spec.ts",
};

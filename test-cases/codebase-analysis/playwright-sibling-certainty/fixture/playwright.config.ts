export default {
  testDir: "tests",
  projects: [
    { name: "dynamic", testMatch: getMatcher(), use: { testIdAttribute: "data-qa" } },
    { name: "fixed", testMatch: ["**/orders.spec.ts", /(?<=prefix)\.ts$/], use: { testIdAttribute: "data-testid" } },
    { name: "excluded", testMatch: "**/returns.spec.ts", testIgnore: getIgnore() },
  ],
};

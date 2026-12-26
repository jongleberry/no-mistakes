export default {
  name: "feather",
  testDir: "e2e",
  use: { storageState: "feather/common.json" },
  projects: [
    { name: "seed", testMatch: "**/seed.spec.ts" },
    {
      name: "robin",
      testMatch: "**/robin.spec.ts",
      dependencies: ["seed"],
      use: { storageState: "feather/state.json" },
    },
    { name: "wren", testMatch: "**/wren.spec.ts", use: { ...JSON.parse("{}") } },
  ],
};

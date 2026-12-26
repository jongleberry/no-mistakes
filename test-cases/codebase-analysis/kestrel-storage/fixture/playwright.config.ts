export default {
  name: "kestrel",
  use: { storageState: "common.json", ...JSON.parse("{}") },
  testDir: "e2e",
  projects: [
    { name: "inner", testMatch: "**/inner.spec.ts", use: { storageState: "inner.json", ...JSON.parse("{}") } },
    { use: { storageState: "outer.json" }, ...JSON.parse("{}"), name: "outer", testMatch: "**/outer.spec.ts", testDir: "e2e" },
    { name: "inherit", testMatch: "**/inherit.spec.ts" },
    { use: { storageState: "merged.json" }, ...{ ...JSON.parse("{}") }, name: "merged", testMatch: "**/merged.spec.ts", testDir: "e2e" },
    { name: "control", testMatch: "**/control.spec.ts", use: { ...JSON.parse("{}"), storageState: "control.json" } },
  ],
};

export default {
  name: "kestrel",
  use: { storageState: "common.json", ...JSON.parse("{}") },
  testDir: "e2e",
  projects: [
    { name: "inner", testMatch: "**/inner.spec.ts", use: { storageState: "inner.json", ...JSON.parse("{}") } },
    { name: "elm", testMatch: "**/elm.spec.ts", use: { storageState: "elm.json" as const, ...JSON.parse("{}") } },
    { name: "ash", testMatch: "**/ash.spec.ts", use: { ...({ storageState: "ash.json" } as const), ...JSON.parse("{}") } },
    { use: { storageState: "outer.json" }, ...JSON.parse("{}"), name: "outer", testMatch: "**/outer.spec.ts", testDir: "e2e" },
    { name: "inherit", testMatch: "**/inherit.spec.ts" },
    { name: "lost", testMatch: "**/lost.spec.ts", use: { storageState: "lost.json", ...JSON.parse("{}") } },
    { use: { storageState: "merged.json" }, ...{ ...JSON.parse("{}") }, name: "merged", testMatch: "**/merged.spec.ts", testDir: "e2e" },
    { name: "control", testMatch: "**/control.spec.ts", use: { ...JSON.parse("{}"), storageState: "control.json" } },
  ],
};

export default {
  name: "marsh",
  testDir: "e2e",
  use: { storageState: "blue.json" },
  projects: [
    { name: "blue", testIgnore: "**/getter.spec.ts" },
    { name: "green", testIgnore: "**/getter.spec.ts", use: { storageState: "green.json" } },
    {
      name: "moss",
      testMatch: "**/getter.spec.ts",
      get use() {
        return { storageState: "green.json" };
      },
    },
  ],
};

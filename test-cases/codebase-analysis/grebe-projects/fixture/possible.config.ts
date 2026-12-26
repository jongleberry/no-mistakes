export default {
  name: "brook",
  projects: [
    {
      name: "seed",
      testDir: "start",
      testMatch: "**/seed.spec.ts",
      use: { storageState: "state.json" },
    },
    { name: "bay", testDir: "coast", dependencies: JSON.parse('["seed"]') },
    { name: "island", testDir: "shore" },
  ],
};

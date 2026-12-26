export default {
  projects: [
    {
      testDir: "start",
      ...JSON.parse("{}"),
      name: "seed",
      testIgnore: /removed\.ts$/,
      testMatch: "initialize.setup.ts",
      dependencies: [],
    },
    { name: "bay", testDir: "coast", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};

export default {
  name: "marsh",
  projects: [
    {
      name: "seed",
      testDir: "start",
      testMatch: process.env.GREBE_MATCH,
      testIgnore: "**/playwright.config.ts",
      use: { storageState: "state.json" },
    },
    { name: "bay", testDir: "coast", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};

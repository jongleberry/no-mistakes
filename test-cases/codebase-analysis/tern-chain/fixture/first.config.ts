export default {
  name: "first",
  testDir: "e2e",
  projects: [
    { name: "seed", testMatch: "**/seed.spec.ts" },
    {
      name: "bridge",
      testDir: "e2e",
      testIgnore: [],
      testMatch: "**/bridge.spec.ts",
      ...(process.env.CI ? { dependencies: ["seed"] } : {}),
    },
  ],
};

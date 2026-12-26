export default {
  testDir: "beach/e2e",
  testMatch: "**/gull.spec.ts",
  projects: [
    { name: "nest", testMatch: "**/*.setup.ts" },
    { name: "gull", ...(process.env.CI ? { dependencies: ["nest"] } : {}) },
    {
      name: "ibis",
      testDir: "beach/e2e",
      testMatch: "**/ibis.spec.ts",
      dependencies: ["finch"],
      ...(process.env.CI ? { dependencies: ["nest"] } : {}),
    },
    {
      ...(process.env.CI ? { dependencies: ["nest"] } : {}),
      name: "tern",
      testDir: "beach/e2e",
      testMatch: "**/tern.spec.ts",
      dependencies: ["finch"],
    },
    { name: "finch", testMatch: "**/finch.spec.ts" },
  ],
};

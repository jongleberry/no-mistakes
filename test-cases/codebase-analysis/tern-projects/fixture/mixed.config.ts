export default {
  testDir: "beach/e2e",
  projects: [
    { name: "nest", testMatch: "**/*.setup.ts" },
    {
      name: "gull",
      testMatch: "**/gull.spec.ts",
      ...(process.env.CI ? { dependencies: ["nest"], testMatch: "**/ibis.spec.ts" } : {}),
      testDir: "beach/e2e",
      testIgnore: [],
    },
  ],
};

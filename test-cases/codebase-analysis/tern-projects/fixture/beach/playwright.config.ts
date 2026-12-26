export default {
  name: "beach",
  testDir: "e2e",
  projects: [
    { name: "nest", testMatch: "**/*.setup.ts" },
    { name: "gull", testMatch: "**/gull.spec.ts", dependencies: ["nest"] },
    { name: "tern", testMatch: "**/tern.spec.ts", dependencies: ["gull"] },
    {
      dependencies: ["finch"],
      ...(true ? { dependencies: ["nest"] } : {}),
      name: "ibis",
      testDir: "e2e",
      testMatch: "**/ibis.spec.ts",
      testIgnore: [],
    },
    { name: "finch", testMatch: "**/finch.spec.ts" },
  ],
};

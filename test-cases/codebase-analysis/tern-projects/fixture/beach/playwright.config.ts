export default {
  name: "beach",
  testDir: "e2e",
  projects: [
    { name: "nest", testMatch: "**/*.setup.ts" },
    { name: "gull", testMatch: "**/gull.spec.ts", dependencies: ["nest"] },
    { name: "tern", testMatch: "**/tern.spec.ts", dependencies: ["gull"] },
    { name: "ibis", testMatch: "**/ibis.spec.ts", dependencies: [...JSON.parse('["nest"]')] },
    { name: "finch", testMatch: "**/finch.spec.ts" },
  ],
};

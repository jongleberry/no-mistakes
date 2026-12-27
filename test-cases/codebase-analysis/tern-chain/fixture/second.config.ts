export default {
  name: "second",
  testDir: "e2e",
  projects: [
    { name: "prepare", testMatch: "**/bridge.spec.ts" },
    { name: "final", testMatch: "**/final.spec.ts", dependencies: ["prepare"] },
  ],
};

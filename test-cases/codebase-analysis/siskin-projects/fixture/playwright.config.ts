export default {
  projects: [
    { name: "seed", testDir: "start", testMatch: JSON.parse('"**/seed.spec.ts"') },
    { name: "pine", testDir: "grove", dependencies: ["seed"] },
    { name: "fir", testDir: "hill", use: { storageState: "state.json" } },
  ],
};

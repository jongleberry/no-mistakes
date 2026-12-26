export default {
  projects: [
    { name: "seed", ...JSON.parse("{}"), testDir: "seed", dependencies: [], testMatch: "**/*.spec.ts", testIgnore: [], use: { storageState: "seed.json" } },
    { ...JSON.parse("{}"), name: "wren", testDir: "wren", dependencies: [], testMatch: "**/*.spec.ts", testIgnore: [], use: { storageState: "wren.json" } },
    { name: "finch", [process.env.PLOVER_OPTION!]: true, testDir: "finch", dependencies: [], testMatch: "**/*.spec.ts", testIgnore: [], use: { storageState: "finch.json" } },
    { name: "viewer", testDir: "viewer", dependencies: ["seed"] },
    { name: "twin", testDir: "twin", dependencies: ["wren"] },
  ],
};

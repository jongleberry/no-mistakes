export default {
  projects: [
    { name: "seed", testDir: "start", use: { storageState: "state.json", ...JSON.parse("{}") } },
    { name: "creek", testDir: "empty", dependencies: ["seed"] },
    { name: "bay", testDir: "coast", dependencies: ["creek"] },
    { name: "island", testDir: "shore" },
  ],
};

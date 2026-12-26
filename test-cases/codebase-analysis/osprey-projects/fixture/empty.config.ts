export default {
  projects: [
    { name: "seed", testDir: "start" },
    { name: "creek", testDir: "empty", dependencies: ["seed"] },
    { name: "bay", testDir: "coast", dependencies: ["creek"] },
    { name: "island", testDir: "shore" },
  ],
};

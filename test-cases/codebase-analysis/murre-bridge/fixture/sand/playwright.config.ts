export default {
  name: "sand",
  projects: [
    { name: "seed", testDir: "seed" },
    { name: "beak", testDir: "beak", dependencies: ["seed"] },
  ],
};

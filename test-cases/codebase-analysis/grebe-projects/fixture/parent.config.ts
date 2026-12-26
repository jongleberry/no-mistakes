export default {
  name: "marsh",
  projects: [
    { name: "seed", testMatch: "**/seed.spec.ts" },
    { name: "bay", testDir: "coast", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};

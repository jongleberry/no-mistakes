export default {
  name: "estuary",
  projects: [
    { name: "seed", testDir: "start", testMatch: "**/seed.spec.ts" },
    { name: "bay", testMatch: "**/bay.spec.ts", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};

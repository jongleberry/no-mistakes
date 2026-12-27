export default {
  projects: [
    { name: JSON.parse('"seed"'), testDir: "start", testMatch: "**/seed.spec.ts" },
    { name: "bay", testDir: "coast", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};

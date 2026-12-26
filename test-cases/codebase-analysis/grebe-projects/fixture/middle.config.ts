export default {
  name: "waterway",
  projects: [
    { name: "seed", testDir: "start", testMatch: "**/seed.spec.ts" },
    { name: "middle", testDir: "coast", testMatch: process.env.GREBE_MATCH,
      testIgnore: "**/playwright.config.ts", dependencies: ["seed"] },
    { name: "leaf", testDir: "delta", dependencies: ["middle"] },
    { name: "sand", testDir: "shore" },
  ],
};

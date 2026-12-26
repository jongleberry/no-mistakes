export default {
  name: "sound",
  projects: [
    { name: "seed", testDir: "start", testMatch: ["**/seed.spec.ts", process.env.EXTRA_MATCH],
      testIgnore: "**/playwright.config.ts" },
    { name: "leaf", testDir: "delta", dependencies: ["seed"] },
    { name: "sand", testDir: "shore" },
  ],
};

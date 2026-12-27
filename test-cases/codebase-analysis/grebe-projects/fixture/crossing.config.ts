export default {
  name: "ford",
  projects: [
    { name: "crossing", testDir: "start", testMatch: "**/seed.spec.ts" },
    { name: "leaf", testDir: "delta", dependencies: ["crossing"] },
    { name: "sand", testDir: "shore" },
  ],
};

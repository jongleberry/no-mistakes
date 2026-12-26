export default {
  name: "estuary",
  projects: [
    { name: "crossing", testDir: "start", testMatch: "**/seed.spec.ts" },
    { name: "leaf", testDir: "delta", dependencies: JSON.parse('["crossing"]') },
    { name: "sand", testDir: "shore" },
  ],
};

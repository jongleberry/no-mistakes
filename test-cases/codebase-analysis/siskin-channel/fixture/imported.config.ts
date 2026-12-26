export default {
  name: "channel",
  projects: [
    { name: "bridge", testDir: "channel" },
    { name: "leaf", testDir: "delta", dependencies: JSON.parse('["bridge"]') },
    { name: "sand", testDir: "shore" },
  ],
};

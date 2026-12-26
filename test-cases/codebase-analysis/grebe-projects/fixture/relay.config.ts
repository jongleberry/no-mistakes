export default {
  name: "relay",
  projects: [
    { name: "crossing", testDir: "coast" },
    { name: "leaf", testDir: "delta", dependencies: JSON.parse('["crossing"]') },
    { name: "sand", testDir: "shore" },
  ],
};

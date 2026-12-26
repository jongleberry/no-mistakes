export default {
  name: "tide",
  projects: [
    { name: "bridge", testDir: "bridge" },
    { name: "leaf", testDir: "leaf", dependencies: ["bridge"] },
    { name: "shore", testDir: "shore" },
    { name: "foam", testDir: "foam", dependencies: ["shore"] },
  ],
};

export default {
  name: "inlet",
  projects: [
    { name: "crossing", testDir: "coast" },
    { name: "leaf", testDir: "delta", dependencies: ["crossing"] },
    { name: "sand", testDir: "shore" },
  ],
};

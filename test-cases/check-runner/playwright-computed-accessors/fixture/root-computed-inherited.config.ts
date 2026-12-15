const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  testDir: "root",
  get [key]() { return "other"; },
  projects: [
    { name: "inherits" },
    { name: "sibling", testDir: "sibling" },
  ],
};

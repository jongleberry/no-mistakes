const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  testDir: "root",
  projects: [
    { name: "computed", get [key]() { return "other"; } },
    { name: "sibling", testDir: "sibling" },
  ],
};

const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  projects: [
    { name: "computed", testDir: "root", get [key]() { return "other"; } },
    { name: "sibling", testDir: "sibling" },
  ],
};

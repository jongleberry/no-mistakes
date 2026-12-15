const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  name: "desktop",
  projects: [
    { name: "desktop", testDir: "root", get [key]() { return "other"; } },
  ],
};

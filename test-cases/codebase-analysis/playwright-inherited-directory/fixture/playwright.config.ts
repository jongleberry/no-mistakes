export default {
  get testDir() { return "unused"; },
  projects: [
    { name: "desktop", testDir: "browser" },
    { name: "mobile", testDir: "unused", ...{ testDir: "mobile" } },
  ],
};

export default {
  get testDir() { return "unused"; },
  projects: [{ name: "base" }],
  ...{ projects: [{ name: "desktop", testDir: "browser" }] },
};

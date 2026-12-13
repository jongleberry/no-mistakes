export default {
  get testDir() { return "unused"; },
  projects: [{ testDir: "browser", ...{ get testDir() { return "mobile"; } } }],
};

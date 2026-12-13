export default {
  name: "other",
  testDir: "browser",
  ...{ projects: [{ get testDir() { return "desktop"; } }] },
};

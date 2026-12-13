export default {
  ...{ projects: [{ get testDir() { return "browser"; }, ...{ testDir: "desktop" } }] },
};

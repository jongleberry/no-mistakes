export default {
  ...getOptions(),
  projects: [{ name: "mobile", get testDir() { return "mobile"; } }],
};

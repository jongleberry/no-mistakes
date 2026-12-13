export default {
  testDir: "tests",
  projects: [{ name: "mobile", get testDir() { return "mobile"; } }],
};

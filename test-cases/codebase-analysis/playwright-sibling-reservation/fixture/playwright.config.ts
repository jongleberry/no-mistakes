export default {
  projects: [
    { name: "desktop", testDir: "browser" },
    { name: "mobile", get testDir() { return "mobile"; } },
  ],
};

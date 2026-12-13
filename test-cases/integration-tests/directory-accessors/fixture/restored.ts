export default {
  get testDir() { return "old"; },
  testDir: "root",
  projects: [
    { name: "web" },
    { name: "mobile", get testDir() { return "old"; }, testDir: "mobile" },
    { name: "desktop", get testDir() { return "old"; }, ...{ testDir: "desktop" } },
  ],
};

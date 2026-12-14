export default {
  projects: [{ name: "browser", testDir: "browser" }],
  workers: process.env.CI ? 2 : 1,
};

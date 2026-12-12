export default {
  projects: [{ testDir: "browser" }],
  ...(process.env.CI ? {} : loadProfile()),
};

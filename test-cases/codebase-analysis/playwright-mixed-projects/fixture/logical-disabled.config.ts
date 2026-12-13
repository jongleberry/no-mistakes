export default {
  projects: [{ testDir: "browser" }],
  ...(process.env.CI ? false : null),
};

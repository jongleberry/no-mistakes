export default {
  projects: [{ testDir: "browser" }],
  ...(process.env.CI && { testDir: "desktop" }),
};

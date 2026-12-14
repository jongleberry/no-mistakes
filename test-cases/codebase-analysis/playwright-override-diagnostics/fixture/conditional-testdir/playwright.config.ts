export default {
  projects: [{ name: "browser", testDir: "browser" }],
  ...(process.env.CI ? { testDir: "ci" } : {}),
};

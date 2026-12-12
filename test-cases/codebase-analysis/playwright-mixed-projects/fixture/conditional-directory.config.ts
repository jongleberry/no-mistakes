export default {
  testDir: "browser",
  projects: [{ name: "web" }],
  ...(process.env.CI ? { testDir: "desktop" } : {}),
};

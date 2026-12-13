export default {
  projects: [{ testDir: "browser" }],
  ...(process.env.CI ? { retries: 2 } : undefined),
};

export default {
  projects: [{ testDir: "desktop", ...{ ...(process.env.CI ? { retries: 2 } : {}) } }],
};

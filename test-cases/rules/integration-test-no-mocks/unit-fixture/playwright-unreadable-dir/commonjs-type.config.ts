module.exports = {
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ }],
};
type Browser = "desktop";

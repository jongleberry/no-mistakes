export default {
  projects: [
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ },
    { name: 'mobile', testDir: 'tests/e2e', testMatch: /never/ },
  ],
};

export default {
  projects: [
    { name: 'desktop', testDir: 'tests/e2e', testMatch: /never/ },
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /users[.]spec[.]ts$/ },
  ],
};

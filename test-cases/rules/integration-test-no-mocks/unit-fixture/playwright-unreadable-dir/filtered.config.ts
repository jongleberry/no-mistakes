export default {
  projects: [
    { name: 'mobile', testDir: 'tests/e2e', testMatch: /[.]ts$/ },
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /[.]e2e[.]ts$/ },
  ],
};

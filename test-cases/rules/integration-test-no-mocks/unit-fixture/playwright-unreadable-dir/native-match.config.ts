export default {
  projects: [
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /e2e\\users[.]spec[.]ts$/ },
  ],
};

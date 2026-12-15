export default {
  projects: [
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ },
    { name: process.env.NAME, testDir: process.env.E2E_DIR },
  ],
};

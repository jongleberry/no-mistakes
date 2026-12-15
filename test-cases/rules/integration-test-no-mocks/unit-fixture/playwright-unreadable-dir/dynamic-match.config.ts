export default {
  testMatch: /never/,
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testMatch: process.env.MATCH }],
};

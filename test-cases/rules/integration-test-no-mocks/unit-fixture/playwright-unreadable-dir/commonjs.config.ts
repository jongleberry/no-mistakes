module.exports = {
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testIgnore: /users[.]spec[.]ts$/ }],
};

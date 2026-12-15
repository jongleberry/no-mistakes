module.exports = {
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testIgnore: /users[.]spec[.]ts$/ }],
};
const config = module.exports;
config.projects[0].testIgnore = /never/;

module.exports = {
  testMatch: /never/,
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR }],
};
module.exports.testMatch = /[.]spec[.]ts$/;

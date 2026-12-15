export default {
  testDir: process.env.E2E_DIR,
  testIgnore: /users[.]spec[.]ts$/,
  projects: [{ name: 'desktop' }],
};

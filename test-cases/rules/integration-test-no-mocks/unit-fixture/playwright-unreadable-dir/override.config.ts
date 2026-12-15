export default {
  testIgnore: /users[.]spec[.]ts$/,
  projects: [
    { name: 'desktop', testDir: process.env.E2E_DIR, testIgnore: /other[.]spec[.]ts$/ },
  ],
};

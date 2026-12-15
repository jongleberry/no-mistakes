export default {
  testIgnore: /[.]spec[.]ts$/,
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testIgnore: undefined }],
};

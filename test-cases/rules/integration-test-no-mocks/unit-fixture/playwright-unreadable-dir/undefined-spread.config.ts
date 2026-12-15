const overrides = { testMatch: undefined, testIgnore: undefined };
export default {
  testMatch: /never/,
  projects: [
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /users/, testIgnore: /other/, ...overrides },
  ],
};

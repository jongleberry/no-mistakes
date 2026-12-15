export default {
  projects: [
    {
      get [key]() { return 'other'; },
      name: 'desktop',
      testMatch: process.env.MATCH,
      testIgnore: [/users[.]spec[.]ts$/, process.env.IGNORE],
    },
  ],
};

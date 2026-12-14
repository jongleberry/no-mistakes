export const defaults = {
  web: [
    {
      name: 'wrong-from-defaults',
      testDir: 'e2e',
      use: { baseURL: 'https://wrong.invalid', testIdAttribute: 'data-wrong' },
    },
  ],
};

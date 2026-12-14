export const metadata = {
  mobile: [{ name: 'mobile', testDir: 'mobile' }],
};

export const overrideWeb = {
  web: [
    {
      name: 'override-web',
      testDir: 'e2e',
      use: { baseURL: 'https://override.invalid', testIdAttribute: 'data-override' },
    },
  ],
};

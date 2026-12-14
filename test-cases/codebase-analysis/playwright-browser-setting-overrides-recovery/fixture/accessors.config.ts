const dynKey = getKey();

export default {
  use: {
    baseURL: 'https://root.invalid',
    testIdAttribute: 'data-root',
  },
  projects: [
    {
      name: 'use-getter-after',
      testDir: 'e2e',
      get testMatch() {
        return ['**/*.spec.ts'];
      },
      get testIgnore() {
        return [];
      },
      get timeout() {
        return 1000;
      },
      use: { baseURL: 'https://stale.invalid' },
      get use() {
        return {};
      },
    },
    {
      name: 'direct-getter',
      testDir: 'e2e',
      baseURL: 'https://stale.invalid',
      get baseURL() {
        return 'x';
      },
      get testIdAttribute() {
        return 'y';
      },
    },
    {
      name: 'computed-use',
      testDir: 'e2e',
      use: { baseURL: 'https://stale.invalid', [dynKey]: 'x' },
    },
    {
      name: 'computed-root',
      baseURL: 'https://stale.invalid',
      testIdAttribute: 'data-stale',
      [dynKey]: 'x',
      testDir: 'e2e',
      testMatch: '**/*.spec.ts',
      testIgnore: [],
    },
  ],
};

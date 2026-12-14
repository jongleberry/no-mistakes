import { sharedOptions } from './shared-options';
import { unresolvable } from './missing-options';

export default {
  use: {
    baseURL: 'https://root.invalid',
    testIdAttribute: 'data-root',
  },
  projects: [
    {
      ...sharedOptions,
      name: 'web',
      testDir: 'e2e',
      testMatch: '**/*.spec.ts',
      testIgnore: [],
    },
    {
      ...unresolvable,
      name: 'preserved',
      testDir: 'other',
      testMatch: '**/*.spec.ts',
      testIgnore: [],
    },
  ],
};

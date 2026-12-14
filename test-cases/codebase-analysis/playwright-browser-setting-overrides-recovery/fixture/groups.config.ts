import { defaults } from './defaults';
import { metadata } from './metadata';

const groups = {
  ...defaults,
  web: [
    {
      name: 'web',
      testDir: 'e2e',
      use: { baseURL: 'https://explicit.invalid', testIdAttribute: 'data-explicit' },
    },
  ],
  ...metadata,
};

export default {
  projects: groups.web,
};

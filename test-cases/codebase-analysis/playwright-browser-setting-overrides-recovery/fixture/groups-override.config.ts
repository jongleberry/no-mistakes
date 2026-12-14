import { defaults } from './defaults';
import { overrideWeb } from './metadata';

const localExplicit = {
  web: [
    {
      name: 'explicit-web',
      testDir: 'e2e',
      use: { baseURL: 'https://explicit.invalid' },
    },
  ],
};

const groups = {
  ...defaults,
  ...localExplicit,
  ...overrideWeb,
};

export default {
  projects: groups.web,
};

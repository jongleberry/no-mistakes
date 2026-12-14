import { sharedOptions } from './shared-options';

export default {
  use: {
    ...sharedOptions,
    testIdAttribute: 'data-root-qa',
    ...(process.env.CI ? { trace: 'on' } : {}),
  },
};

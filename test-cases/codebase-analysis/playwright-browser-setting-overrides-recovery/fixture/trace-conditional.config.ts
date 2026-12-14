const traceOnly = process.env.CI ? { trace: 'on' } : {};
const innerTrace = { trace: 'on' };
const extraMeta = { ...traceOnly };

export default {
  use: {
    baseURL: 'https://root.invalid',
    testIdAttribute: 'data-root',
  },
  projects: [
    {
      name: 'literal-with-trace',
      testDir: 'e2e',
      use: {
        testIdAttribute: 'data-qa',
        ...(!process.env.CI ? { ...innerTrace } : {}),
        ...(process.env.CI === 'true' ? { retries: 1 } : {}),
      },
    },
    {
      name: 'inherit-with-trace',
      testDir: 'e2e',
      use: {
        ...(process.env.CI ? { trace: 'on' } : {}),
        ...(process.env.CI && { retries: 2 }),
        ...(false && { video: 'on' }),
        ...null,
        ...undefined,
      },
    },
    {
      name: 'local-alias-trace',
      testDir: 'e2e',
      use: {
        ...extraMeta,
      },
    },
  ],
};

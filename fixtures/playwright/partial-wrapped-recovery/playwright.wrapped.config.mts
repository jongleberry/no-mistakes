import { defineConfig } from '@playwright/test';

function wrapConfig<T>(config: T): T {
  return config;
}

export default wrapConfig(
  defineConfig({
    name: 'web',
    testDir: './tests',
    projects: [{ name: 'chromium' }],
  }),
);

import { defineConfig } from '@playwright/test';
import { checkTimeouts } from './validators.mts';

export default checkTimeouts(
  defineConfig({
    name: 'web',
    testDir: './tests',
    projects: [{ name: 'chromium' }],
  }),
);

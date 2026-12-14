import { defineConfig } from '@playwright/test';
import { checkTimeouts } from './validators.mts';

export default checkTimeouts(
  defineConfig({
    name: 'admin',
    testDir: './admin-tests',
    projects: [{ name: 'chromium' }],
  }),
);

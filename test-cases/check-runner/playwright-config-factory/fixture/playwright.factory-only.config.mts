import { defineConfig } from '@playwright/test';
import { createAppPlaywrightConfig } from './playwright/config/shared-config.mts';

export default defineConfig(
  createAppPlaywrightConfig({
    testDir: './playwright/tests',
    projects: [
      { name: 'setup', testDir: './playwright/setup', testMatch: '**/*.setup.mts' },
      { name: 'chromium', dependencies: ['setup'] },
    ],
  }),
);

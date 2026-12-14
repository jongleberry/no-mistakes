import { defineConfig } from '@playwright/test';
import {
  createAppPlaywrightConfig,
  validateTimeouts,
} from './playwright/config/shared-config.mts';

export default validateTimeouts(
  defineConfig(
    createAppPlaywrightConfig({
      testDir: './playwright/tests',
      projects: [
        { name: 'setup', testDir: './playwright/setup', testMatch: '**/*.setup.mts' },
        { name: 'chromium', dependencies: ['setup'] },
      ],
    }),
  ),
);

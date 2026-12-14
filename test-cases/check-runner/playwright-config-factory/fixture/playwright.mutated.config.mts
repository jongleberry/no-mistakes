import { defineConfig } from '@playwright/test';
import {
  createAppPlaywrightConfig,
  mutateProjects,
} from './playwright/config/shared-config.mts';

const config = defineConfig(
  createAppPlaywrightConfig({
    testDir: './playwright/tests',
    projects: [
      { name: 'setup', testDir: './playwright/setup', testMatch: '**/*.setup.mts' },
      { name: 'chromium', dependencies: ['setup'] },
    ],
  }),
);
mutateProjects(config);
export default config;

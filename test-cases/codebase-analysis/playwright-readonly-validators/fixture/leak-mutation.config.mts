import { defineConfig } from '@playwright/test';
import { leakConfig } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
leakConfig(config);
export default config;

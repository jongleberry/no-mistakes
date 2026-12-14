import { defineConfig } from '@playwright/test';
import * as validators from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
validators.checkTimeouts(config);
export default config;

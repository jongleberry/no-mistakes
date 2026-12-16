import { defineConfig } from '@playwright/test';
import { checkTimeouts } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});

checkTimeouts(config);
checkTimeouts(config);
checkTimeouts(config);

export default config;

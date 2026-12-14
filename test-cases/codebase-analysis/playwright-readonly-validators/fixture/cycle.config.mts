import { defineConfig } from '@playwright/test';
import { checkCycle } from './cycle-a.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
checkCycle(config);
export default config;

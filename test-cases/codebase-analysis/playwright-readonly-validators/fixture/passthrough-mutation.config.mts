import { defineConfig } from '@playwright/test';
import { checkTimeouts } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
const alias = checkTimeouts(config);
alias.projects = [];
export default config;

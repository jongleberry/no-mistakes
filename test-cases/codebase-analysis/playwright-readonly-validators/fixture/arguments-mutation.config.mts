import { defineConfig } from '@playwright/test';
import { useArguments } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
useArguments(config);
export default config;

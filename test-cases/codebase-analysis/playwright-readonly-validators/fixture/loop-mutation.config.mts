import { defineConfig } from '@playwright/test';
import { mutateInLoop } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
mutateInLoop(config);
export default config;

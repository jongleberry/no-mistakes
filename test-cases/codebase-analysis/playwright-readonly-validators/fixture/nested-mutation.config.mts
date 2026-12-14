import { defineConfig } from '@playwright/test';
import { writeNested } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
writeNested(config.projects);
export default config;

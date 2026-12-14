import { defineConfig } from '@playwright/test';
import { mutateThroughBox } from './validators.mts';

const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
mutateThroughBox(config);
export default config;

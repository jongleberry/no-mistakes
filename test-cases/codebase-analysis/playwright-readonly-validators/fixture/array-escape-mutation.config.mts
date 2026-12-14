import { defineConfig } from '@playwright/test';
import { leakInArray } from './validators.mts';

const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
leakInArray(config);
export default config;

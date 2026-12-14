import { defineConfig } from '@playwright/test';
import { leakInObject } from './validators.mts';

const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
leakInObject(config);
export default config;

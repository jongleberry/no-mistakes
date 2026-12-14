import { defineConfig } from '@playwright/test';
import { leakBoxed } from './validators.mts';

const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
leakBoxed(config);
export default config;

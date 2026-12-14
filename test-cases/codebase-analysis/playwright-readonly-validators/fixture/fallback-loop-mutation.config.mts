import { defineConfig } from '@playwright/test';
import { normalizeFallback } from './validators.mts';

const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
normalizeFallback(config);
export default config;

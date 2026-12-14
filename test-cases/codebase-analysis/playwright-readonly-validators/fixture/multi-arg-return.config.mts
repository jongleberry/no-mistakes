import { defineConfig } from '@playwright/test';
import { validateWithLimit } from './validators.mts';

const config = defineConfig({
  timeout: 30_000,
  projects: [{ name: 'web', testDir: './e2e' }],
});
const validated = validateWithLimit(config, 60_000);
validated.testDir = './mobile';
export default config;

import { defineConfig } from '@playwright/test';
import { validate } from './reassigned-fn.mts';

const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
validate(config);
export default config;

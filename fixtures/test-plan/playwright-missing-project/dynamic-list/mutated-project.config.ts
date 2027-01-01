import { defineConfig } from '@playwright/test';
const proj = { name: 'desktop' };
if (process.env.CI) proj.name = 'obsolete';
export default defineConfig({
  testDir: './spec',
  projects: [proj],
});

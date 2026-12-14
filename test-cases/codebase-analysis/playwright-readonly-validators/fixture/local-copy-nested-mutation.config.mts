import { defineConfig } from '@playwright/test';

const copy = <T extends Record<string, unknown>>(c: T) => ({ ...c });
const config = defineConfig({
  projects: [{ name: 'web', testDir: './e2e' }],
});
const cloned = copy(config);
cloned.projects![0].testDir = './mobile';
export default config;

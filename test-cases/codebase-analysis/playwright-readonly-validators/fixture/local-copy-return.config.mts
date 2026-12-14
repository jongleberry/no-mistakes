import { defineConfig } from '@playwright/test';

const copy = <T extends Record<string, unknown>>(c: T) => ({ ...c });
const config = defineConfig({
  projects: [{ name: 'web', testDir: './tests' }],
});
copy(config).testDir = './mobile';
export default config;

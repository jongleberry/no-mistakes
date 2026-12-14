import { defineConfig } from '@playwright/test';

function validate<T extends { testDir?: string }>(config: T, result: T = config): T {
  return result;
}

const config = defineConfig({
  projects: [{ name: 'web', testDir: './tests' }],
});
validate(config, undefined).testDir = './mobile';
export default config;

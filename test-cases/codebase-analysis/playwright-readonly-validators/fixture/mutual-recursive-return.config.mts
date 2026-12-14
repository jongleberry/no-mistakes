import { defineConfig } from '@playwright/test';

function validateA<T extends { testDir?: string }>(config: T, passes: number): T {
  if (passes === 0) return config;
  return validateB(config, passes - 1);
}

function validateB<T extends { testDir?: string }>(config: T, passes: number): T {
  if (passes === 0) return config;
  return validateA(config, passes - 1);
}

const config = defineConfig({
  projects: [{ name: 'web', testDir: './tests' }],
});
const checked = validateA(config, 1);
checked.testDir = './mobile';
export default config;

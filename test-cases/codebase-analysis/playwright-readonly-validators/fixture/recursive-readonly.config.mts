import { defineConfig } from '@playwright/test';

function validate<T>(config: T, passes: number): T {
  if (passes === 0) return config;
  return validate(config, passes - 1);
}

const config = defineConfig({
  projects: [{ name: 'web', testDir: './tests' }],
});
const checked = validate(config, 1);
if (!checked) throw new Error('missing');
export default config;

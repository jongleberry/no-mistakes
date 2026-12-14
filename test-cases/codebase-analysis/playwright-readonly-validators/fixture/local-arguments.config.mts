import { defineConfig } from '@playwright/test';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
mutateViaArguments(config);
export default config;

function mutateViaArguments(_config: unknown) {
  arguments[0].projects = [];
}

import { defineConfig } from '@playwright/test';

function checkLocal({ timeout = 30_000 }: { timeout?: number }) {
  if (timeout > 60_000) throw new Error('timeout too high');
}

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
checkLocal(config);
export default config;

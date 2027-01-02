import { defineConfig } from '@playwright/test';
declare const baseConfig: Record<string, unknown>;
export default defineConfig({
  ...baseConfig,
  testDir: './spec',
});

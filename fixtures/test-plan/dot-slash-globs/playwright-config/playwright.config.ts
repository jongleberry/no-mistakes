import { defineConfig } from '@playwright/test';

// Playwright does not match a pattern that starts with "./", so this ignores nothing.
export default defineConfig({ testDir: 'e2e', testIgnore: './slow.spec.ts' });

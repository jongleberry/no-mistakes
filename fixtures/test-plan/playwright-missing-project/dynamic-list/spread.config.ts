import { defineConfig } from '@playwright/test';
declare const extraProjects: Array<{ name: string }>;
export default defineConfig({
  testDir: './spec',
  projects: [{ name: 'desktop' }, ...extraProjects],
});

import { defineConfig } from '@playwright/test';
declare function buildProjects(env: string): Array<{ name: string }>;
export default defineConfig({
  testDir: './spec',
  projects: buildProjects('ci'),
});

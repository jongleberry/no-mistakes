import { defineConfig } from '@playwright/test';

const setup = { name: 'setup', testMatch: /setup\.spec\.ts/ };
setup.timeout = 1;

export default defineConfig({
  testDir: './spec',
  projects: [
    setup,
    { name: 'desktop', testMatch: /desktop\.spec\.ts/, dependencies: ['setup'] },
    { name: 'admin', testMatch: /admin\.spec\.ts/, dependencies: ['other'] },
    { name: 'other', testMatch: /other\.spec\.ts/ },
  ],
});

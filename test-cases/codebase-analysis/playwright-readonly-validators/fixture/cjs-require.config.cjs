const { defineConfig } = require('@playwright/test');
const { checkTimeouts } = require('./validators.mts');
const validators = require('./validators.mts');

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
checkTimeouts(config);
validators.checkTimeouts(config);
module.exports = config;

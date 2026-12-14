import { defineConfig } from '@playwright/test';
import {
  checkTimeouts,
  forwardedValidator,
  reexportedDefault,
} from './reexport.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
checkTimeouts(config);
forwardedValidator(config);
reexportedDefault(config);
export default config;

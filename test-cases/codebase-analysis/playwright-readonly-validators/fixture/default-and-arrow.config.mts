import { defineConfig } from '@playwright/test';
import defaultValidator, { checkDestructured, checkFnExpr } from './validators.mts';

const config = defineConfig({
  testDir: './tests',
  projects: [{ name: 'chromium' }],
});
defaultValidator(config);
checkDestructured(config);
checkFnExpr(config);
export default config;

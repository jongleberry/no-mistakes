import { defineConfig } from '@playwright/test'
import getUseOptions from './arrow'
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })

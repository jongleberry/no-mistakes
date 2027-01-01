import { defineConfig } from '@playwright/test'
import { getUseOptions } from './factory'
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })

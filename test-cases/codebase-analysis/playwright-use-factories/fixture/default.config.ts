import { defineConfig } from '@playwright/test'
import getUseOptions from './default'
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })

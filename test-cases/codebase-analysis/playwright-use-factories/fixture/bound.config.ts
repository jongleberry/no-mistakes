import { defineConfig } from '@playwright/test'
import getUseOptions from './bound'
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })

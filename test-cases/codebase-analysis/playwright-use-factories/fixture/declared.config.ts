import { defineConfig } from '@playwright/test'
import getUseOptions from './declared'
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })

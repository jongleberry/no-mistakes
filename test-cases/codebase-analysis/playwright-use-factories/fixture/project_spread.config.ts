import { defineConfig } from '@playwright/test'
import { arrow as getUseOptions } from './factory'
export default defineConfig({ testDir: 'e2e', projects: [{ name: 'web', use: { ...getUseOptions(), headless: true } }] })

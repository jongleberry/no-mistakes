import { defineConfig } from 'vitest/config'
import { shared } from './vitest.passed-presets'

export default defineConfig({ test: { ...shared } })

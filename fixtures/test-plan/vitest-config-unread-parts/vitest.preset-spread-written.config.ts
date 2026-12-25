import { defineConfig } from 'vitest/config'
import { shared } from './vitest.written-presets'

export default defineConfig({ test: { ...shared } })

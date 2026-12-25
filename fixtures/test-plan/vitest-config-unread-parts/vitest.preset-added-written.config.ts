import { defineConfig } from 'vitest/config'
import { added } from './vitest.written-presets'

export default defineConfig({ test: { ...added } })

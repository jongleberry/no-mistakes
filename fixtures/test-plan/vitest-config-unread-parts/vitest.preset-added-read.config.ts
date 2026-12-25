import { defineConfig } from 'vitest/config'
import { added } from './vitest.read-presets'

export default defineConfig({ test: { ...added } })

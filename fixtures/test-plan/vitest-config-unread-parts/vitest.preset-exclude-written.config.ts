import { defineConfig } from 'vitest/config'
import { narrowed } from './vitest.written-presets'

export default defineConfig({ test: { ...narrowed } })

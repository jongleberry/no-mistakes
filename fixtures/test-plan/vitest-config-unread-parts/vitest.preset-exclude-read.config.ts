import { defineConfig } from 'vitest/config'
import { narrowed } from './vitest.read-presets'

export default defineConfig({ test: { ...narrowed } })

import { defineConfig } from 'vitest/config'
import { createShared } from './vitest.written-presets'

export default defineConfig({ test: { ...createShared() } })

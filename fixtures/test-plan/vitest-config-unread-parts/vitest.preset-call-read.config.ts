import { defineConfig } from 'vitest/config'
import { createShared } from './vitest.read-presets'

export default defineConfig({ test: { ...createShared() } })

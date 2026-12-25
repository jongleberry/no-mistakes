import { defineConfig } from 'vitest/config'
import { local } from './vitest.written-presets'

export default defineConfig({ test: { ...local.fast } })

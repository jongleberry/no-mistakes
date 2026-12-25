import { defineConfig } from 'vitest/config'
import { local } from './vitest.passed-presets'

export default defineConfig({ test: { ...local.fast } })

import { defineConfig } from 'vitest/config'
import { local } from './vitest.read-presets'

export default defineConfig({ test: { ...local.fast } })

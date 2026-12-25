import { defineConfig } from 'vitest/config'
import { workspace } from './vitest.written-presets'

export default defineConfig({ test: { ...workspace } })

import { defineConfig } from 'vitest/config'
import { workspace } from './vitest.read-presets'

export default defineConfig({ test: { ...workspace } })

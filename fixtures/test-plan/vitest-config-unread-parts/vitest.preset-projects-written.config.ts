import { defineConfig } from 'vitest/config'
import { projects } from './vitest.written-presets'

export default defineConfig({ test: { projects } })

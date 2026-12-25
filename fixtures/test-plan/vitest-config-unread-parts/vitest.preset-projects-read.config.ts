import { defineConfig } from 'vitest/config'
import { projects } from './vitest.read-presets'

export default defineConfig({ test: { projects } })

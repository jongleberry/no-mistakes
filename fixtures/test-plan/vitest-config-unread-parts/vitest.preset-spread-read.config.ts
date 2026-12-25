import { defineConfig } from 'vitest/config'
import { shared } from './vitest.read-presets'

export default defineConfig({ test: { ...shared } })

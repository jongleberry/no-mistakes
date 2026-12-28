import { defineConfig } from 'vitest/config'

const base = { test: { setupFiles: ['./a.mts'] as const } }
unknown([...base.test.setupFiles])
export default defineConfig(base)

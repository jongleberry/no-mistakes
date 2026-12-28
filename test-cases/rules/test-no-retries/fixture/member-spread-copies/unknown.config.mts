import { defineConfig } from 'vitest/config'

const base = { test: { setupFiles: [getFile()] } }
unknown([...base.test.setupFiles])
export default defineConfig(base)

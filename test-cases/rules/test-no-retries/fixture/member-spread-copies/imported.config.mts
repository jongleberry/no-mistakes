import { defineConfig } from 'vitest/config'
import { files } from './files.mts'

const base = { test: { setupFiles: files } }
unknown([...base.test.setupFiles])
export default defineConfig(base)

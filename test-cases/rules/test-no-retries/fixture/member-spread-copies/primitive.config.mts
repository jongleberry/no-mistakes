import { defineConfig } from 'vitest/config'

const base = { test: { setupFiles: ['./a.mts'] } }
const copy = [...base.test.setupFiles]
copy[0] = './b.mts'
export default defineConfig(base)

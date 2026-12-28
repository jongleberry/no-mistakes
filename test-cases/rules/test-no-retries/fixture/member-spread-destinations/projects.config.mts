import { defineConfig } from 'vitest/config'

const base = { test: { projects: [{ test: { retry: 2 } }, { test: { retry: 3 } }] } }
export default defineConfig({ test: { projects: [...base.test.projects] } })

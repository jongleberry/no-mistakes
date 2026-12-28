import { defineConfig } from 'vitest/config'

const base = { test: { projects: [{ test: { retry: 0 } }] } }
const copy = [...base.test.projects]
copy[0].test.retry = 2
export default defineConfig(base)

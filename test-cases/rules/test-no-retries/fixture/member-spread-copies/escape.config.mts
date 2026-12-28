import { defineConfig } from 'vitest/config'

const base = { test: { projects: [{ test: { retry: 0 } }] } } satisfies SomeType
unknown([...base.test.projects])
export default defineConfig(base)

import { defineConfig } from 'vitest/config'

const base = { test: { projects: [{ test: { retry: 0 } }] } };
[...base.test.projects][0].test.retry = 2
export default defineConfig(base)

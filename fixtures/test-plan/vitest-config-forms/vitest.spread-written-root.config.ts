import { defineConfig } from 'vitest/config'

const base: { test?: { include: string[] } } = {}
base.test = { include: ['src/**/*.test.ts', 'checks/**/*.check.ts'] }

export default defineConfig({ ...base })

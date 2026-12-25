import { defineConfig } from 'vitest/config'

const base: { include?: string[]; setupFiles?: string[] } = {}
base.include = ['src/**/*.test.ts', 'checks/**/*.check.ts']
base.setupFiles = ['./vitest.setup.ts']

export default defineConfig({ test: { ...base } })

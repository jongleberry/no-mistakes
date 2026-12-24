import { defineConfig } from 'vitest/config'

const include = ['src/**/*.test.ts']
export const count = include.push('checks/**/*.check.ts')

export default defineConfig({ test: { include, setupFiles: ['./vitest.setup.ts'] } })

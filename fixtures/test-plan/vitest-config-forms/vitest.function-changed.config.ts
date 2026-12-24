import { defineConfig } from 'vitest/config'

const include = ['src/**/*.test.ts']

export default defineConfig(({ mode }) => {
  if (mode === 'checks') include.push('checks/**/*.check.ts')
  return { test: { include, setupFiles: ['./vitest.setup.ts'] } }
})

import { defineConfig } from 'vitest/config'

const include = ['src/**/*.test.ts']
const count = include.push('checks/**/*.check.ts')

export default defineConfig({
  test: { include, setupFiles: ['./vitest.setup.ts'], env: { COUNT: String(count) } },
})

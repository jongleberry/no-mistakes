import { defineConfig } from 'vitest/config'

const coverage: { provider: 'v8'; reporter?: string[] } = { provider: 'v8' }
const env: Record<string, string> = { MODE: 'test' }
const reporters = ['default']
if (process.env.CI) {
  coverage.reporter = ['lcov']
  env.LEVEL = 'debug'
  reporters.push('junit')
}
const shared = {
  include: ['src/**/*.test.ts'],
  exclude: ['src/legacy/**'],
  coverage,
  env,
  reporters,
}

export default defineConfig({ test: { ...shared } })

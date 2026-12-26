import { defineConfig } from 'vitest/config'

const groups = {
  unit: {
    include: ['src/**/*.test.ts'],
    exclude: ['src/legacy/**'],
    coverage: { provider: 'v8' } as { provider: 'v8'; reporter?: string[] },
    env: { MODE: 'test' } as Record<string, string>,
    reporters: ['default'],
  },
}
if (process.env.CI) groups.unit.coverage.reporter = ['lcov']
groups.unit.env['LEVEL'] = 'debug'
groups.unit.reporters.push('junit')

export default defineConfig({ test: { ...groups.unit } })

import { defineConfig } from 'vitest/config'

const groups = {
  fast: { include: ['src/**/*.test.ts'], exclude: ['src/legacy/**'] },
}
groups.fast.include.push('client/src/**/*.test.ts')
groups.fast.exclude.push('src/private/**')

export default defineConfig({ test: groups.fast })

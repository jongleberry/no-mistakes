import { defineConfig, mergeConfig } from 'vitest/config'

const excluded = ['src/legacy/**']
excluded.push('src/private/**')

export default mergeConfig(
  defineConfig({ test: { include: ['src/**/*.test.ts'] } }),
  defineConfig({ test: { exclude: excluded } }),
)

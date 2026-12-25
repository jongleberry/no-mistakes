import { loadEnv } from 'vite'
import { configDefaults, defineConfig } from 'vitest/config'
import { sourceAliases } from './presets/aliases'

const sources = ['src/**/*.test.ts', 'checks/**/*.check.ts']

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '')
  const uncovered = configDefaults.exclude.concat(['e2e/**'])
  const alias = sourceAliases(sources)
  return {
    resolve: { alias },
    test: {
      env,
      include: [...configDefaults.include, ...sources],
      setupFiles: ['./vitest.setup.ts'],
      coverage: { exclude: uncovered },
    },
  }
})

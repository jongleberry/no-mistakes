import path from 'node:path'
import { configDefaults, defineConfig } from 'vitest/config'
import { sourceAliases } from './presets/aliases'

const include = ['src/**/*.test.ts', 'checks/**/*.check.ts']
const cacheDir = path.resolve(__dirname, '.vite')
const alias = sourceAliases(include)
const uncovered = configDefaults.exclude.concat(['e2e/**'])
const extended = (more: string[]) => include.push(...more)
const labels = { of: (patterns: string[]) => patterns.map((pattern) => `test:${pattern}`) }
const joined = labels.of(include).join(',')
const unique = [...new Set(include)]

function longest(patterns: string[]): number {
  return patterns.length > 1 ? longest(patterns.slice(1)) : patterns.length
}
const length = longest(include)

export default defineConfig({
  cacheDir,
  resolve: { alias },
  define: { EXTENDED: JSON.stringify(typeof extended), JOINED: joined, COUNT: unique.length + length },
  test: { include, setupFiles: ['./vitest.setup.ts'], coverage: { exclude: uncovered } },
})

import { configDefaults, defineConfig, defineProject, mergeConfig } from 'vitest/config'
import path from 'node:path'
import react from '@vitejs/plugin-react'

const a = 'a.mts'
const plugins = { plugins: [react()], test: {} }
const extra = { plugins: [react()], test: {} }
const env = { test: { env: { A: '1' } } }
const coverage = { test: { coverage: { enabled: true } } }
const alias = { test: { alias: [{ find: 'a', replacement: 'b' }] } }
const reporters = { test: { reporters: ['default', ['junit', { outputFile: 'x' }]] } }
const local = { test: { setupFiles: [a] } }
const resolved = { test: { setupFiles: [path.resolve('a.mts')] } }
const url = { test: { setupFiles: [new URL('./a.mts', import.meta.url).pathname] } }
const conditional = { test: { setupFiles: [...(process.env.CI ? ['c'] : []), 'a'] } }
const exclude = { test: { exclude: [...configDefaults.exclude, 'e2e/**'] } }
const direct = { test: { exclude: [...configDefaults.exclude, 'e2e/**'] } }
const inherited = { test: { retry: 2, alias: [{ find: 'a', replacement: 'b' }] } }
const override = { test: { coverage: { enabled: true } } }
const plainPlugins = { plugins: [react()], test: {} }
const plainAlias = { test: { alias: [{ find: 'a', replacement: 'b' }] } }

export default defineConfig({ test: { projects: [
  plugins, { ...plugins, plugins: [...plugins.plugins] },
  extra, { ...extra, plugins: [...extra.plugins, react()] },
  env, { ...env, test: { ...env.test, env: { ...env.test.env, B: '2' } } },
  coverage, { ...coverage, test: { ...coverage.test, coverage: { ...coverage.test.coverage, all: true } } },
  alias, defineProject({ ...alias, test: { ...alias.test, alias: [...alias.test.alias] } }),
  reporters, { ...reporters, test: { ...reporters.test, reporters: [...reporters.test.reporters] } } as const,
  local, { ...local, test: { ...local.test, setupFiles: [...local.test.setupFiles] } },
  resolved, { ...resolved, test: { ...resolved.test, setupFiles: [...resolved.test.setupFiles] } },
  url, { ...url, test: { ...url.test, setupFiles: [...url.test.setupFiles] } },
  conditional, { ...conditional, test: { ...conditional.test, setupFiles: [...conditional.test.setupFiles] } },
  exclude, { ...exclude, test: { ...exclude.test, exclude: [...exclude.test.exclude, 'x/**'] } } satisfies SomeType,
  direct, { ...direct, test: { ...direct.test, exclude: direct.test.exclude } },
  inherited, { ...inherited, test: { ...inherited.test, alias: [...inherited.test.alias] } },
  override, mergeConfig({}, { ...override, test: { ...override.test, retry: 2, coverage: { ...override.test.coverage } } }),
  plainPlugins, { ...plainPlugins, plugins: plainPlugins.plugins },
  plainAlias, { ...plainAlias, test: { ...plainAlias.test, alias: plainAlias.test.alias } },
] } })

const coverage: { provider: string; reporter?: string[] } = { provider: 'v8' }
if (process.env.CI) coverage.reporter = ['lcov']

const included = ['src/**/*.test.ts']

export const shared = {
  include: included,
  exclude: ['src/legacy/**'],
  coverage,
  env: { MODE: 'test' } as Record<string, string>,
  reporters: ['default'],
}
shared.env.LEVEL = 'debug'
shared.env['REGION'] = 'eu'
if (process.env.CI) shared.reporters.push('junit')

export const lists = { include: included, exclude: ['src/legacy/**'], coverage }

export const local = {
  fast: { include: included, env: { MODE: 'test' } as Record<string, string> },
}
local.fast.env.LEVEL = 'debug'

export const added: { globals: boolean; retry?: number } = { globals: true }
added.retry = 2

export function createShared() {
  return shared
}

export const narrowed = { exclude: ['src/legacy/**', 'src/private/**'] }

export const projects = [
  { test: { name: 'unit', include: included, coverage } },
  { test: { name: 'client', include: ['client/src/**/*.test.ts'] } },
]
export const workspace = { projects }

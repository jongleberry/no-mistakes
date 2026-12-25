const include = ['src/**/*.test.ts']
include.push('client/src/**/*.test.ts')

export const shared = { include, exclude: ['src/legacy/**'] }

export const lists = { include: ['src/**/*.test.ts'] }
lists.include.push('client/src/**/*.test.ts')

export const local = { fast: { include: ['src/**/*.test.ts'] } }
local.fast.include.push('client/src/**/*.test.ts')

export const added: { globals: boolean; include?: string[] } = { globals: true }
added.include = ['client/checks/**/*.check.ts']

const own = { include: ['src/**/*.test.ts'] }
own.include.push('client/src/**/*.test.ts')
export function createShared() {
  return own
}

const excluded = ['src/legacy/**']
excluded.push('src/private/**')
export const narrowed = { exclude: [...excluded] }

export const projects = [{ test: { name: 'unit', include: ['src/**/*.test.ts'] } }]
projects.push({ test: { name: 'client', include: ['client/src/**/*.test.ts'] } })
export const workspace = { projects }

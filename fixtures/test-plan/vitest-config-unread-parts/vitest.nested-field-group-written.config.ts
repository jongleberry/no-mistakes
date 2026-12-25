import { defineConfig } from 'vitest/config'

// The group has the name of a config field, but it holds lists of tests.
const server = { include: ['src/**/*.test.ts'] }
const groups = { server }
server.include.push('client/src/**/*.test.ts')

export default defineConfig({ test: { ...groups.server } })

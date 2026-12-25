import { defineConfig } from 'vitest/config'
import { local } from './vitest.member-groups'

const groups = { ...local }
local.fast.include.push('client/src/**/*.test.ts')

export default defineConfig({
  test: { projects: [{ test: { name: 'fast', ...groups.fast } }] },
})

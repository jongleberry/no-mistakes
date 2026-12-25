import { defineConfig } from 'vitest/config'
import { local } from './vitest.member-groups'

const groups = { ...local }
groups.fast.include.push('client/src/**/*.test.ts')

export default defineConfig({ test: { ...groups.fast } })

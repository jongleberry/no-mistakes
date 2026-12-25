import { groupName } from '@acme/vitest-groups'
import { defineConfig } from 'vitest/config'
import { local } from './vitest.member-groups'

const groups = { ...local, [groupName]: { include: ['client/src/**/*.test.ts'] } }

export default defineConfig({ test: { ...groups.fast } })

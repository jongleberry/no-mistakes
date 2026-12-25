import shared from '@acme/vitest-groups'
import { defineConfig } from 'vitest/config'
import { local } from './vitest.member-groups'

const groups = { ...shared, ...local, slow: { include: ['tests/**/*.spec.ts'] } }

export default defineConfig({ test: { ...groups.fast } })

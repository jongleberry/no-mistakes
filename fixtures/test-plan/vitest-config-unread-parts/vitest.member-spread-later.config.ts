import shared from '@acme/vitest-groups'
import { defineConfig } from 'vitest/config'
import { local } from './vitest.member-groups'

const groups = { ...local, ...shared }

export default defineConfig({ test: { ...groups.fast } })

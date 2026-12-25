import { defineConfig } from 'vitest/config'
import { local } from './vitest.written-presets'

const groups = { ...local }

export default defineConfig({ test: { ...groups.fast } })

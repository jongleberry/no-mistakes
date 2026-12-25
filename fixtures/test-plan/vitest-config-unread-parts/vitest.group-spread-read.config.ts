import { defineConfig } from 'vitest/config'
import { local } from './vitest.read-presets'

const groups = { ...local }

export default defineConfig({ test: { ...groups.fast } })

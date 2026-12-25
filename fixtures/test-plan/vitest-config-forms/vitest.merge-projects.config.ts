import { defineConfig, mergeConfig } from 'vitest/config'
import { projects, setups } from './presets/shared'

export default mergeConfig(setups, defineConfig({ test: { projects } }))

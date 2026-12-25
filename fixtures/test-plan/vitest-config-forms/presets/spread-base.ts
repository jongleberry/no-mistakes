import shared from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from '../vite.config'

export default mergeConfig(viteConfig, defineConfig({ test: { ...shared } }))
